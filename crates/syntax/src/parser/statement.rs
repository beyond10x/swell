//! Statements and declarations (clause 14, `#sec-ecmascript-language-statements-and-declarations`),
//! and the bodies of scripts and functions with their directive prologues
//! (`#sec-directive-prologues-and-the-use-strict-directive`).
//!
//! Every ES5 statement is parsed, `with` in non-strict code included (slice 2), and the `let` and
//! `const` declarations of slice 6 (`#sec-let-and-const-declarations`) in a script, a function
//! body, a block, a `case` clause and the head of a `for`, a `for`-`in` or a `for`-`of`
//! (`#sec-for-in-and-for-of-statements`, and of `for await` in async code). In non-strict code
//! `let` is an identifier where no declaration can stand: before a token that cannot start a
//! binding, and in the place of a Statement (the body of `if`, a loop, `with` or a label), where
//! `let [` is an error (the lookahead of ExpressionStatement, `#sec-expression-statement`).
//! A function declaration stands at the top of a body, where it is var scoped, and in a block, a
//! `case` clause and a `try`, `catch` or `finally` block, where it is lexically scoped to that
//! statement list (`#sec-block`, `#sec-switch-statement`), in strict and non-strict code.
//! An `async` function declaration and an async generator declaration (slice 10) stand where a
//! function declaration does, and neither stands as the body of a statement or as a labelled
//! item, in any code (`parser/function.rs`).
//! A class declaration stands where a declaration does and is parsed whole, its heritage held
//! (`parser/class.rs`). An `import` or `export` declaration is a ModuleItem only
//! (`parser/module.rs`): as a statement, in a Script or inside a module, it is a SyntaxError;
//! `import.meta` and `import(` start an ExpressionStatement (`parser/expression.rs`, which held
//! `import(` until `story:dynamic-import`). The Annex B forms of non-strict code
//! `if (x) function f() {}` (the clause is a Block of that one declaration, B.3.3) and
//! `L: function f() {}` (the label is dropped and the declaration stands in its place, B.3.1;
//! `Parser::labelled`) are parsed; the `var` binding and the duplicate declarations Annex B gives
//! a function declaration in a block of non-strict code (B.3.2) wait for later stories of slice
//! 18, so that such code answers as strict code does until then. An object or array binding
//! pattern (`#sec-destructuring-binding-patterns`) stands where a declarator, a for-in or for-of
//! head or a `catch` clause binds a name. Labelled statements and labelled `break` and `continue`
//! (`#sec-labelled-statements`), a `catch` without a parameter (`#sec-try-statement`) and
//! automatic semicolon insertion (`#sec-rules-of-automatic-semicolon-insertion`) are slice 2's.
//!
//! As in `expression.rs`, the functions that stay on the Rust stack while the parser recurses are
//! kept small; [`Parser::statement`] picks the parser of a statement through one function
//! pointer.

use super::{Parser, R};
use crate::ast::{
    BindingTarget, CatchClause, DeclKind, Expr, ExprId, ForInStmt, ForInTarget, ForInit, ForStmt,
    IterationKind, Name, PatternKind, Span, Stmt, StmtId, SwitchCase, TryStmt, VarDeclarator,
};
use crate::early;
use crate::error;
use crate::scope;
use crate::token::{Keyword, Punct, Token, TokenKind};
use alloc::format;
use alloc::vec::Vec;

/// Where a statement stands in the list that reads it, where that decides whether a `using`
/// declaration may stand there: a `using` declaration is no item of a `case` or `default`
/// clause and none of the top level of a Script (ContainsUsing of the StatementList of a
/// CaseClause, a DefaultClause and a ScriptBody, `#sec-switch-statement-static-semantics-early-errors`,
/// `#sec-scripts-static-semantics-early-errors`). The list sets it right before it reads one
/// statement and [`Parser::statement`] takes it, so a statement nested in that one sees none.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Direct {
    #[default]
    Plain,
    /// An item of the top level of a Script, which eval code is too.
    ScriptTop,
    /// An item of a `case` or `default` clause.
    Case,
}

/// The message that says an `await using` declaration has no `await` to stand under.
const AWAIT_USING_OUTSIDE_ASYNC: &str =
    "an await using declaration needs an async function or a module";

/// A using declaration as an early error names it.
fn describe(kind: DeclKind) -> &'static str {
    match kind {
        DeclKind::AwaitUsing => "an await using declaration",
        _ => "a using declaration",
    }
}

/// Whether `token`, the one after `using`, starts the BindingList of a UsingDeclaration on the
/// line of `using` (`using [no LineTerminator here] BindingList`): a name, or a `{` that no
/// expression can follow `using` with, so a binding pattern is told apart from an expression
/// there. A `[` is no start: `using[x]` is an element access.
fn starts_using_binding(token: &Token) -> bool {
    !token.newline_before
        && matches!(
            token.kind,
            TokenKind::Name(_) | TokenKind::Punct(Punct::LBrace)
        )
}

/// Whether `token`, the one after `await`, is the word `using` on the line of `await`, written
/// without an escape.
fn is_using_after_await(token: &Token) -> bool {
    !token.escaped
        && !token.newline_before
        && matches!(&token.kind, TokenKind::Name(n) if n == "using")
}

/// Where a statement stands, which decides what a `function` there is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// The top level of a script or function body: a `FunctionDeclaration` is a
    /// `HoistableDeclaration` of the body.
    Body,
    /// A `StatementList` inside a block, a `case` clause or a `try`, `catch` or `finally` block,
    /// where a `let` or `const` declaration stands and a function declaration is lexically
    /// scoped (`#sec-block-static-semantics-lexicallyscopeddeclarations`).
    Block,
    /// The `Statement` of an `if` clause, where Annex B allows a function declaration in
    /// non-strict code (`#sec-functiondeclarations-in-ifstatement-statement-clauses`).
    IfClause,
    /// The `Statement` of a loop, where no declaration stands.
    Statement,
    /// The `LabelledItem` of a labelled statement at the top of a body or in a block, where
    /// Annex B allows a function declaration in non-strict code
    /// (`#sec-labelled-function-declarations`).
    Labelled,
    /// The `LabelledItem` of a labelled statement that is itself the statement of a loop or an
    /// `if` clause, where IsLabelledFunction rules a function declaration out in any code
    /// (`#sec-labelled-function-declarations`, Note).
    LabelledInStatement,
}

type StmtParser<'a, 'm> = fn(&mut Parser<'a, 'm>) -> R<StmtId>;

/// The message of a `const` declaration where only a Statement may stand: the body of `if`, a
/// loop or `with`, or a labelled item (`#sec-ecmascript-language-statements-and-declarations`).
const LEXICAL_AS_STATEMENT: &str = "lexical declaration where a statement must stand";

/// Whether a token after `let` starts the binding of a LexicalDeclaration: a name or a binding
/// pattern (`#sec-let-and-const-declarations`).
pub(super) fn starts_binding(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Name(_) | TokenKind::Punct(Punct::LBracket) | TokenKind::Punct(Punct::LBrace)
    )
}

/// How a pattern of a declaration of `kind` binds its names.
fn pattern_kind(kind: DeclKind) -> PatternKind {
    if kind.is_lexical() {
        PatternKind::Initialize
    } else {
        PatternKind::Var
    }
}

impl<'a, 'm> Parser<'a, 'm> {
    /// The statements of a script (`top` true) or a function body, up to the end of the input or
    /// the `}` that closes the body; and whether its directive prologue holds a Use Strict
    /// Directive, which makes the rest of the body strict mode code.
    pub(super) fn body(&mut self, top: bool) -> R<(Vec<StmtId>, bool)> {
        self.enter()?;
        let script = core::mem::take(&mut self.script_pending);
        let mut body = Vec::new();
        let mut prologue = true;
        let mut use_strict = false;
        while !self.at_eof() && (top || !self.is(Punct::RBrace)) {
            let directive = self.directive_candidate(prologue);
            if script {
                self.direct = Direct::ScriptTop;
            }
            let stmt = self.statement(Place::Body)?;
            self.push_item(&mut body, stmt)?;
            prologue = self.directive_end(stmt, directive, &mut use_strict);
        }
        self.leave();
        Ok((body, use_strict))
    }

    /// The offsets of the string literal at the current token, while in the prologue.
    #[inline(never)]
    fn directive_candidate(&self, prologue: bool) -> Option<(u32, u32)> {
        match &self.tok.kind {
            TokenKind::String(_) if prologue => Some((self.tok.start, self.tok.end)),
            _ => None,
        }
    }

    /// After a statement of the prologue: whether the prologue goes on. A Use Strict Directive
    /// makes the code from here on strict.
    #[inline(never)]
    fn directive_end(
        &mut self,
        stmt: StmtId,
        directive: Option<(u32, u32)>,
        use_strict: &mut bool,
    ) -> bool {
        let Some((start, end)) = directive else {
            return false;
        };
        if !self.is_directive(stmt, start, end) {
            return false;
        }
        let raw = self.src.get(start as usize..end as usize).unwrap_or(&[]);
        if scope::is_use_strict(raw) {
            *use_strict = true;
            self.strict = true;
        }
        true
    }

    /// Whether `stmt` is an `ExpressionStatement` that consists entirely of the string literal
    /// token at `start..end`.
    #[inline(never)]
    fn is_directive(&self, stmt: StmtId, start: u32, end: u32) -> bool {
        let Some(Stmt::Expression(e)) = self.ast.stmt(stmt).map(|n| &n.stmt) else {
            return false;
        };
        self.expr_node(*e).is_some_and(|n| {
            matches!(n.expr, Expr::String(_))
                && !n.parenthesized
                && n.span.start == start
                && n.span.end == end
        })
    }

    /// A `Statement` or `Declaration` standing at `place`.
    pub(super) fn statement(&mut self, place: Place) -> R<StmtId> {
        self.enter()?;
        let direct = core::mem::take(&mut self.direct);
        let parse = self.statement_kind(place, direct)?;
        let s = parse(self)?;
        self.leave();
        Ok(s)
    }

    /// Which parser takes the statement at the current token; reports the ones that cannot stand
    /// at `place`.
    #[inline(never)]
    fn statement_kind(&mut self, place: Place, direct: Direct) -> R<StmtParser<'a, 'm>> {
        Ok(match &self.tok.kind {
            TokenKind::Punct(Punct::LBrace) => Parser::block_statement,
            TokenKind::Punct(Punct::Semicolon) => Parser::empty_statement,
            TokenKind::Keyword(k) => match *k {
                Keyword::Var => Parser::var_statement,
                Keyword::If => Parser::if_statement,
                Keyword::Do => Parser::do_while,
                Keyword::While => Parser::while_statement,
                Keyword::For => Parser::for_statement,
                Keyword::Continue | Keyword::Break => Parser::break_or_continue,
                Keyword::Return => Parser::return_statement,
                Keyword::With => {
                    if self.strict {
                        return self.fail_here(early::WITH_IN_STRICT);
                    }
                    Parser::with_statement
                }
                Keyword::Switch => Parser::switch_statement,
                Keyword::Throw => Parser::throw_statement,
                Keyword::Try => Parser::try_statement,
                Keyword::Debugger => Parser::debugger_statement,
                Keyword::Function => match place {
                    Place::Body | Place::Block => Parser::function_declaration_statement,
                    // A generator declaration stands only where a declaration does, in every
                    // mode: Annex B (`#sec-functiondeclarations-in-ifstatement-statement-clauses`,
                    // `#sec-labelled-function-declarations`) admits a plain FunctionDeclaration
                    // only.
                    _ if self.peek()?.kind == TokenKind::Punct(Punct::Star) => {
                        return self.fail_here(match place {
                            Place::Labelled | Place::LabelledInStatement => {
                                "labelled generator declaration"
                            }
                            _ => "generator declaration as the body of a statement",
                        });
                    }
                    // `#sec-functiondeclarations-in-ifstatement-statement-clauses`: in non-strict
                    // code the clause is read as if the declaration stood in a Block of its own.
                    Place::IfClause if !self.strict => Parser::if_clause_function,
                    Place::IfClause | Place::Statement => {
                        return self.fail_here("function declaration as the body of a statement");
                    }
                    // `#sec-labelled-function-declarations`: in non-strict code the item of a
                    // label may be a FunctionDeclaration; `Parser::labelled` drops the label.
                    Place::Labelled if !self.strict => Parser::function_declaration_statement,
                    Place::Labelled => {
                        return self.fail_here("labelled function declaration in strict mode code");
                    }
                    Place::LabelledInStatement => {
                        return self
                            .fail_here("labelled function declaration as the body of a statement");
                    }
                },
                // A ClassDeclaration is a Declaration: never the body of a statement or a
                // labelled item, in any code (`parser/class.rs`).
                Keyword::Class => match place {
                    Place::Body | Place::Block => Parser::class_declaration_statement,
                    Place::Labelled | Place::LabelledInStatement => {
                        return self.fail_here("labelled class declaration");
                    }
                    Place::IfClause | Place::Statement => {
                        return self.fail_here("class declaration as the body of a statement");
                    }
                },
                Keyword::Const => match place {
                    Place::Body | Place::Block => Parser::var_statement,
                    _ => return self.fail_here(LEXICAL_AS_STATEMENT),
                },
                // An ImportDeclaration or ExportDeclaration is a ModuleItem only: the Module
                // goal reads one at its top level (`parser/module.rs`) and never asks for a
                // statement there.
                Keyword::Export => return self.fail_here(error::EXPORT_OUTSIDE_MODULE),
                // `import(` and `import.` start an ExpressionStatement, whose ImportCall or
                // ImportMeta `parser/expression.rs` makes.
                Keyword::Import => {
                    let next = match &self.peek()?.kind {
                        TokenKind::Punct(p) => Some(*p),
                        _ => None,
                    };
                    match next {
                        Some(Punct::Dot | Punct::LParen) => Parser::expression_statement,
                        _ => return self.fail_here(error::IMPORT_OUTSIDE_MODULE),
                    }
                }
                _ => Parser::expression_statement,
            },
            TokenKind::Name(name) => {
                let plain = !self.tok.escaped;
                let (is_let, is_async) = (plain && name == "let", plain && name == "async");
                let (is_using, is_await) = (plain && name == "using", plain && name == "await");
                let next = self.peek()?;
                if next.kind == TokenKind::Punct(Punct::Colon) {
                    return Ok(match place {
                        Place::Statement | Place::IfClause | Place::LabelledInStatement => {
                            Parser::labelled_statement_in_statement
                        }
                        Place::Body | Place::Block | Place::Labelled => Parser::labelled_statement,
                    });
                }
                // `using` before a name on its line starts a UsingDeclaration
                // (`#sec-let-and-const-declarations`); no expression statement has a name after
                // a name on one line. `await using` is read after the other cases, which need
                // the token after `await`.
                if is_using && starts_using_binding(next) {
                    return self.using_declaration(DeclKind::Using, place, direct);
                }
                let await_using = is_await && is_using_after_await(next);
                // `let` before a name or a binding pattern starts a LexicalDeclaration where a
                // declaration may stand, across a line end too; elsewhere it is an identifier, and
                // an ExpressionStatement may not start with `let [`.
                if is_let && starts_binding(&next.kind) {
                    return match place {
                        Place::Body | Place::Block => Ok(Parser::var_statement),
                        _ if next.kind == TokenKind::Punct(Punct::LBracket) => {
                            self.fail_here("let [ may not start an expression statement")
                        }
                        _ => Ok(Parser::expression_statement),
                    };
                }
                // `async [no LineTerminator here] function` starts an AsyncFunctionDeclaration,
                // or with a `*` an AsyncGeneratorDeclaration, where a declaration stands, and no
                // ExpressionStatement anywhere (`#sec-expression-statement`); Annex B admits a
                // plain FunctionDeclaration only.
                if is_async
                    && next.kind == TokenKind::Keyword(Keyword::Function)
                    && !next.newline_before
                {
                    return match place {
                        Place::Body | Place::Block => Ok(Parser::function_declaration_statement),
                        Place::Labelled | Place::LabelledInStatement => {
                            self.fail_here("labelled async function declaration")
                        }
                        Place::IfClause | Place::Statement => {
                            self.fail_here("async function declaration as the body of a statement")
                        }
                    };
                }
                // `await using` before a name on their line starts an AwaitUsingDeclaration,
                // where `await` is a keyword; where it is not, no expression statement starts
                // so either.
                if await_using && self.await_using_follows()? {
                    return self.using_declaration(DeclKind::AwaitUsing, place, direct);
                }
                Parser::expression_statement
            }
            _ => Parser::expression_statement,
        })
    }

    /// Pushes `stmt`, which started at `start` and ends at the previous token.
    #[inline(never)]
    pub(super) fn make_stmt(&mut self, stmt: Stmt, start: Span) -> R<StmtId> {
        let span = self.finish(start);
        self.push_stmt(stmt, span)
    }

    fn empty_statement(&mut self) -> R<StmtId> {
        let start = self.start();
        self.advance()?;
        self.make_stmt(Stmt::Empty, start)
    }

    fn debugger_statement(&mut self) -> R<StmtId> {
        let start = self.start();
        self.advance()?;
        self.semicolon()?;
        self.make_stmt(Stmt::Debugger, start)
    }

    /// `continue LabelIdentifier? ;` and `break LabelIdentifier? ;`: a restricted production, so a
    /// label on the next line is a statement of its own.
    fn break_or_continue(&mut self) -> R<StmtId> {
        let start = self.start();
        let is_break = self.is_keyword(Keyword::Break);
        self.advance()?;
        let label = if matches!(self.tok.kind, TokenKind::Name(_)) && !self.ends_statement_here() {
            let name = self.binding_identifier()?;
            Some(self.charged(self.m.boxed(name))?)
        } else {
            None
        };
        self.semicolon()?;
        let stmt = if is_break {
            Stmt::Break(label)
        } else {
            Stmt::Continue(label)
        };
        self.make_stmt(stmt, start)
    }

    /// `LabelIdentifier : LabelledItem` (`#sec-labelled-statements`) at the top of a body or in a
    /// block.
    fn labelled_statement(&mut self) -> R<StmtId> {
        self.labelled(Place::Labelled)
    }

    /// A labelled statement that is the statement of a loop or an `if` clause.
    fn labelled_statement_in_statement(&mut self) -> R<StmtId> {
        self.labelled(Place::LabelledInStatement)
    }

    fn labelled(&mut self, item: Place) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.label_head()?;
        self.label_enter(id)?;
        let body = self.statement(item)?;
        self.label_leave();
        if self.is_function_declaration(body) {
            let declaration = self.label_drop(id, body)?;
            self.leave();
            return Ok(declaration);
        }
        if let Some(Stmt::Labelled { body: b, .. }) = self.stmt_mut(id) {
            *b = body;
        }
        let id = self.complete_stmt(id, start)?;
        self.leave();
        Ok(id)
    }

    /// Pushes the label of the reserved node `id` on [`Parser::labels`] for the parse of its
    /// item, the growth charged first.
    #[inline(never)]
    fn label_enter(&mut self, id: StmtId) -> R<()> {
        let m = self.m;
        let entry = (id.0, self.outer_yields.len());
        let pushed = m.push(&mut self.labels, entry);
        self.charged(pushed)
    }

    /// Takes off the label [`Parser::label_enter`] pushed.
    #[inline(never)]
    fn label_leave(&mut self) {
        self.labels.pop();
    }

    /// Whether `s` is a function declaration statement.
    #[inline(never)]
    fn is_function_declaration(&self, s: StmtId) -> bool {
        matches!(
            self.ast.stmt(s).map(|n| &n.stmt),
            Some(Stmt::FunctionDeclaration(_))
        )
    }

    /// The label of the reserved node `id` labels the function declaration `declaration`
    /// (`#sec-labelled-function-declarations`, non-strict code): the node is no part of the tree
    /// and the declaration stands in its place, so the walk of the early errors never meets the
    /// label. Its duplicate-label rule (`#sec-labelled-statements-static-semantics-early-errors`:
    /// ContainsDuplicateLabels) is answered here, against the labels of the same function, field
    /// initializer or static block that enclose the statement. The node cannot be taken out of the
    /// arena, which later nodes follow: it becomes an empty statement that no list reaches, and
    /// what it held is credited. Answers `declaration`.
    #[inline(never)]
    fn label_drop(&mut self, id: StmtId, declaration: StmtId) -> R<StmtId> {
        let context = self.outer_yields.len();
        let mut duplicate = None;
        if let Some(Stmt::Labelled { label, .. }) = self.ast.stmt(id).map(|n| &n.stmt) {
            let enclosing = self.labels.iter().rev().take_while(|(_, c)| *c == context);
            for (outer, _) in enclosing {
                if let Some(Stmt::Labelled { label: l, .. }) =
                    self.ast.stmt(StmtId(*outer)).map(|n| &n.stmt)
                    && l.name == label.name
                {
                    duplicate = Some((format!("duplicate label {}", label.name), label.span));
                    break;
                }
            }
        }
        if let Some((message, span)) = duplicate {
            return self.fail_at(message, span);
        }
        let m = self.m;
        if let Some(stmt) = self.stmt_mut(id) {
            m.release(core::mem::replace(stmt, Stmt::Empty));
        }
        Ok(declaration)
    }

    /// `if (x) function f() {}` in non-strict code
    /// (`#sec-functiondeclarations-in-ifstatement-statement-clauses`): the clause is a Block that
    /// holds the one declaration, with the span of the declaration, as `block_statement` makes
    /// one.
    fn if_clause_function(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.reserve_stmt(Stmt::Block(Vec::new()));
        let declaration = self.function_declaration_statement()?;
        self.append(id, List::Block, declaration)?;
        let id = self.complete_stmt(id, start)?;
        self.leave();
        Ok(id)
    }

    /// The `LabelIdentifier :` of a labelled statement: reserves its node.
    #[inline(never)]
    fn label_head(&mut self) -> R<StmtId> {
        let label = self.binding_identifier()?;
        let label = self.charged(self.m.boxed(label))?;
        self.expect(Punct::Colon)?;
        Ok(self.reserve_stmt(Stmt::Labelled {
            label,
            body: StmtId(u32::MAX),
        }))
    }

    fn expression_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let e = self.expression(false)?;
        self.semicolon()?;
        let s = self.make_stmt(Stmt::Expression(e), start)?;
        self.leave();
        Ok(s)
    }

    pub(super) fn function_declaration_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.function_declaration()?;
        let s = self.make_stmt(Stmt::FunctionDeclaration(id), start)?;
        self.leave();
        Ok(s)
    }

    fn block_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.reserve_stmt(Stmt::Block(Vec::new()));
        self.statement_list(id, List::Block)?;
        let id = self.complete_stmt(id, start)?;
        self.leave();
        Ok(id)
    }

    /// `{ StatementList }`, each statement appended to the list `list` of the statement `id`.
    fn statement_list(&mut self, id: StmtId, list: List) -> R<()> {
        self.enter()?;
        self.expect(Punct::LBrace)?;
        while self.block_goes_on()? {
            let s = self.statement(Place::Block)?;
            self.append(id, list, s)?;
        }
        self.leave();
        Ok(())
    }

    /// Appends `s` to the list `list` of the statement `id`.
    #[inline(never)]
    fn append(&mut self, id: StmtId, list: List, s: StmtId) -> R<()> {
        let m = self.m;
        let target = match (self.stmt_mut(id), list) {
            (Some(Stmt::Block(body)), List::Block) => body,
            (Some(Stmt::Try(t)), List::Try) => &mut t.block,
            (Some(Stmt::Try(t)), List::Catch) => match &mut t.handler {
                Some(h) => &mut h.body,
                None => return Ok(()),
            },
            (Some(Stmt::Try(t)), List::Finally) => match &mut t.finalizer {
                Some(f) => f,
                None => return Ok(()),
            },
            (Some(Stmt::Switch { cases, .. }), List::Case) => match cases.last_mut() {
                Some(c) => &mut c.body,
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
        let pushed = m.push(target, s);
        self.charged(pushed)
    }

    /// Consumes the `}` that closes a block; whether a statement follows instead.
    fn block_goes_on(&mut self) -> R<bool> {
        if self.eat(Punct::RBrace)? {
            return Ok(false);
        }
        if self.at_eof() {
            return self.unexpected();
        }
        Ok(true)
    }

    /// A `BindingIdentifier` or a `LabelIdentifier`; a name written with an escape may not spell a
    /// reserved word. Where a binding pattern may stand it is read first
    /// ([`Parser::pattern_literal`]).
    ///
    /// The first call after `parser/module.rs` set [`Parser::default_declaration`] reads the
    /// name of the declaration of `export default`, which may have none
    /// (`HoistableDeclaration[+Default]`, `ClassDeclaration[+Default]`, `#sec-exports`): at a
    /// token that is no name it answers an empty name, which allocates nothing, and
    /// `parser/module.rs` takes it off the function or class once the declaration is read.
    #[inline(never)]
    pub(super) fn binding_identifier(&mut self) -> R<Name> {
        let span = self.start();
        if core::mem::take(&mut self.default_declaration)
            && !matches!(self.tok.kind, TokenKind::Name(_))
        {
            return Ok(Name {
                name: alloc::string::String::new(),
                span,
            });
        }
        self.check_escaped_keyword()?;
        match &self.tok.kind {
            TokenKind::Name(n) => {
                let name = super::copy_name(self.m, n);
                let name = self.charged(name)?;
                self.advance()?;
                Ok(Name {
                    name,
                    span: self.finish(span),
                })
            }
            _ => self.unexpected(),
        }
    }

    /// A `VariableStatement`, or a `LexicalDeclaration` (`let` or `const`, whose early errors
    /// are `early.rs`'s).
    pub(super) fn var_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.reserve_declaration();
        let kind = self.declaration_kind();
        self.hold_using(kind, start);
        self.declaration_keyword(kind)?;
        self.var_declarations(id, false)?;
        self.semicolon()?;
        let id = self.complete_stmt(id, start)?;
        self.leave();
        Ok(id)
    }

    /// The kind of the declaration whose keyword is the current token: `var`, `const`, `using`,
    /// `await` (of `await using`) or `let`.
    #[inline(never)]
    fn declaration_kind(&self) -> DeclKind {
        if self.is_keyword(Keyword::Var) {
            DeclKind::Var
        } else if self.is_keyword(Keyword::Const) {
            DeclKind::Const
        } else if self.is_name("using") {
            DeclKind::Using
        } else if self.is_name("await") {
            DeclKind::AwaitUsing
        } else {
            DeclKind::Let
        }
    }

    /// The keyword of the declaration of `kind` at the current token, which is one token or, for
    /// an `await using` declaration, two; an `await using` one at the top level of a module sets
    /// [[HasTLA]] ([`Parser::await_at_top_level`]).
    #[inline(never)]
    fn declaration_keyword(&mut self, kind: DeclKind) -> R<()> {
        if kind == DeclKind::AwaitUsing {
            self.await_at_top_level();
            self.advance()?;
        }
        self.advance()
    }

    /// Holds the declaration of `kind` that starts at `span`, when it is a `using` or an
    /// `await using` one (slice 15): the parse goes on, so the grammar and the early errors of
    /// the declaration are reported first. The two calls of [`Parser::hold`] here are the ones
    /// `story:using-declarations-run` and `story:await-using-declarations-run` delete, each
    /// with its line of `HOLDS`.
    #[inline(never)]
    fn hold_using(&mut self, kind: DeclKind, span: Span) {
        match kind {
            DeclKind::Using => self.hold("using declaration", 15, span),
            DeclKind::AwaitUsing => self.hold("await using declaration", 15, span),
            _ => {}
        }
    }

    /// Whether the name after the `using` that follows the current `await`, on their line, starts
    /// a BindingList: the current token is `await` and the one after it `using`.
    #[inline(never)]
    fn await_using_follows(&mut self) -> R<bool> {
        let third = self.peek_second()?;
        Ok(starts_using_binding(third))
    }

    /// The parser of a `using` or `await using` declaration (`kind`) that starts the statement at
    /// `place`: the declaration of the list that reads it, or the error of its place. An
    /// `await using` declaration needs [Await]; neither stands as the body of a statement, nor
    /// as an item of a `case` or `default` clause or of the top level of a Script.
    #[inline(never)]
    fn using_declaration(
        &mut self,
        kind: DeclKind,
        place: Place,
        direct: Direct,
    ) -> R<StmtParser<'a, 'm>> {
        if kind == DeclKind::AwaitUsing && !self.awaits {
            return self.fail_here(AWAIT_USING_OUTSIDE_ASYNC);
        }
        match (place, direct) {
            (Place::Body | Place::Block, Direct::Plain) => Ok(Parser::var_statement),
            (Place::Body | Place::Block, Direct::ScriptTop) => self.fail_here(format!(
                "{} is not allowed at the top level of a script",
                describe(kind)
            )),
            (Place::Body | Place::Block, Direct::Case) => self.fail_here(format!(
                "{} is not allowed directly in a case or default clause",
                describe(kind)
            )),
            _ => self.fail_here(format!("{} is not allowed here", describe(kind))),
        }
    }

    /// Reserves the node of the declaration whose keyword is the current token.
    #[inline(never)]
    fn reserve_declaration(&mut self) -> StmtId {
        let kind = self.declaration_kind();
        self.reserve_stmt(Stmt::Var(kind, Vec::new()))
    }

    /// A `VariableDeclarationList` or a `BindingList`, appended to the declarators of `id` (a
    /// declaration or a `for` whose head is one); `no_in` in the head of a `for`.
    fn var_declarations(&mut self, id: StmtId, no_in: bool) -> R<()> {
        self.enter()?;
        loop {
            self.declarator_name(id)?;
            if self.eat(Punct::Eq)? {
                let e = self.assignment(no_in)?;
                self.declarator_init(id, e);
            }
            if !self.eat(Punct::Comma)? {
                break;
            }
        }
        self.leave();
        Ok(())
    }

    fn declarators(&mut self, id: StmtId) -> Option<&mut Vec<VarDeclarator>> {
        match self.stmt_mut(id) {
            Some(Stmt::Var(_, list)) => Some(list),
            Some(Stmt::For(f)) => match &mut f.init {
                Some(ForInit::Var(_, list)) => Some(list),
                _ => None,
            },
            _ => None,
        }
    }

    /// The `BindingIdentifier` or `BindingPattern` of a declarator, appended to the declarators
    /// of `id`. Its frame stays on the stack while a pattern is read, so it holds only ids.
    fn declarator_name(&mut self, id: StmtId) -> R<()> {
        self.no_using_pattern(id)?;
        let pattern = self.pattern_literal()?;
        self.push_declarator(id, pattern)
    }

    /// A using declaration binds names only (`BindingList[~Pattern]`): an error at a `{` or `[`
    /// where the declarator `id` is going to read one.
    #[inline(never)]
    fn no_using_pattern(&mut self, id: StmtId) -> R<()> {
        if !self.is(Punct::LBrace) && !self.is(Punct::LBracket) {
            return Ok(());
        }
        let kind = self.declaration_of(id);
        if kind.is_using() {
            return self.fail_here(format!("{} cannot bind a pattern", describe(kind)));
        }
        Ok(())
    }

    /// The kind of the declaration `id`, or of the declaration in the head of the `for`
    /// statement `id`; `var` for any other statement.
    #[inline(never)]
    fn declaration_of(&self, id: StmtId) -> DeclKind {
        match self.ast.stmt(id).map(|n| &n.stmt) {
            Some(Stmt::Var(kind, _)) => *kind,
            Some(Stmt::For(f)) => match &f.init {
                Some(ForInit::Var(kind, _)) => *kind,
                _ => DeclKind::Var,
            },
            _ => DeclKind::Var,
        }
    }

    /// The object or array literal a binding pattern at the current `{` or `[` covers, read;
    /// `None` at any other token.
    pub(super) fn pattern_literal(&mut self) -> R<Option<ExprId>> {
        if self.is(Punct::LBrace) {
            return Ok(Some(self.object()?));
        }
        if self.is(Punct::LBracket) {
            return Ok(Some(self.array()?));
        }
        Ok(None)
    }

    /// The declarator of the binding `pattern` read, or of the `BindingIdentifier` at the
    /// current token, appended to the declarators of `id`.
    #[inline(never)]
    fn push_declarator(&mut self, id: StmtId, pattern: Option<ExprId>) -> R<()> {
        let kind = self.declaration_of(id);
        let target = self.binding_target(pattern, pattern_kind(kind))?;
        let m = self.m;
        let pushed = match self.declarators(id) {
            Some(list) => m.push(list, VarDeclarator { target, init: None }),
            None => {
                m.release(target);
                Ok(())
            }
        };
        self.charged(pushed)
    }

    /// The `BindingIdentifier` at the current token, or the ObjectBindingPattern or
    /// ArrayBindingPattern (`#sec-destructuring-binding-patterns`) whose literal `pattern` was
    /// read ([`Parser::pattern_literal`]), read again with its names bound as `kind` says
    /// ([`Parser::reread_as_pattern`]).
    #[inline(never)]
    pub(super) fn binding_target(
        &mut self,
        pattern: Option<ExprId>,
        kind: PatternKind,
    ) -> R<BindingTarget> {
        let Some(e) = pattern else {
            return Ok(BindingTarget::Identifier(self.binding_identifier()?));
        };
        self.reread_as_pattern(e, kind)?;
        Ok(BindingTarget::Pattern(self.bound_names(e)?))
    }

    #[inline(never)]
    fn declarator_init(&mut self, id: StmtId, e: ExprId) {
        if let Some(d) = self.declarators(id).and_then(|l| l.last_mut()) {
            d.init = Some(e);
        }
    }

    /// `( Expression )` after `if`, `while` and `switch`, with the keyword before it.
    fn condition(&mut self) -> R<ExprId> {
        self.enter()?;
        self.advance()?;
        self.expect(Punct::LParen)?;
        let e = self.expression(false)?;
        self.expect(Punct::RParen)?;
        self.leave();
        Ok(e)
    }

    fn if_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let test = self.condition()?;
        let consequent = self.statement(Place::IfClause)?;
        let alternate = self.else_clause()?;
        let s = self.make_stmt(
            Stmt::If {
                test,
                consequent,
                alternate,
            },
            start,
        )?;
        self.leave();
        Ok(s)
    }

    fn else_clause(&mut self) -> R<Option<StmtId>> {
        if !self.is_keyword(Keyword::Else) {
            return Ok(None);
        }
        self.enter()?;
        self.advance()?;
        let s = self.statement(Place::IfClause)?;
        self.leave();
        Ok(Some(s))
    }

    fn do_while(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        self.advance()?;
        let body = self.statement(Place::Statement)?;
        let test = self.do_while_end()?;
        let s = self.make_stmt(Stmt::DoWhile { body, test }, start)?;
        self.leave();
        Ok(s)
    }

    /// `while ( Expression ) ;` after the body of a do-while. A missing `;` after its `)` is
    /// inserted whatever follows (`#sec-rules-of-automatic-semicolon-insertion`, rule 1, third
    /// case).
    fn do_while_end(&mut self) -> R<ExprId> {
        if !self.is_keyword(Keyword::While) {
            return self.unexpected();
        }
        let test = self.condition()?;
        self.eat(Punct::Semicolon)?;
        Ok(test)
    }

    /// `with ( Expression ) Statement` (`#sec-with-statement`) in non-strict code; in strict
    /// code it is the early error of `#sec-with-statement-static-semantics-early-errors`. Its
    /// `Statement` is no declaration, and no labelled function (IsLabelledFunction).
    fn with_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let object = self.condition()?;
        let body = self.statement(Place::Statement)?;
        let s = self.make_stmt(Stmt::With { object, body }, start)?;
        self.leave();
        Ok(s)
    }

    fn while_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let test = self.condition()?;
        let body = self.statement(Place::Statement)?;
        let s = self.make_stmt(Stmt::While { test, body }, start)?;
        self.leave();
        Ok(s)
    }

    /// Reserves the node of a `for` statement, its record boxed and charged first.
    #[inline(never)]
    fn reserve_for(&mut self) -> R<StmtId> {
        let record = self.charged(self.m.boxed(ForStmt {
            init: None,
            test: None,
            update: None,
            body: StmtId(u32::MAX),
        }))?;
        Ok(self.reserve_stmt(Stmt::For(record)))
    }

    /// `for (;;)`, `for-in`, `for-of` and, where [Await] is set, `for await` of a for-of head
    /// (`#sec-for-statement`, `#sec-for-in-and-for-of-statements`); the head declares with
    /// `var`, `let` or `const`. Outside [Await] `for await` is no `for` statement.
    fn for_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.reserve_for()?;
        let awaits = self.for_head(id)?;
        match self.for_iteration(id, awaits)? {
            Some(iteration) => {
                self.for_in_head(id, start, iteration)?;
                self.for_in_rest(id, iteration)?;
            }
            None => self.for_rest(id)?,
        }
        let id = self.complete_stmt(id, start)?;
        self.leave();
        Ok(id)
    }

    /// The kind of the `for` statement `id` whose head is read up to its first `;`, `in` or
    /// `of`: a for-in before `in`, a for-of before `of` after a head, `None` for `for (;;)`. A
    /// head after `for await` is a for-of head or a grammar error: `for await ( ... of ... )` is
    /// the only production with `await` (`#sec-for-in-and-for-of-statements`).
    #[inline(never)]
    fn for_iteration(&mut self, id: StmtId, awaits: bool) -> R<Option<IterationKind>> {
        let of = self.is_name("of") && self.has_for_init(id);
        if awaits {
            if !of {
                return self.unexpected();
            }
            return Ok(Some(IterationKind::AsyncIterate));
        }
        if self.is_keyword(Keyword::In) {
            Ok(Some(IterationKind::Enumerate))
        } else if of {
            Ok(Some(IterationKind::Iterate))
        } else {
            Ok(None)
        }
    }

    /// `for (` or, where [Await] is set, `for await (`, and what stands before the first `;`,
    /// `in` or `of`, recorded as the `init` of `id`; answers whether `await` stood there. The
    /// target of a for-of may not start with the token `let`
    /// (`for ( [lookahead ∉ { let, async of }] LeftHandSideExpression of ...`), and `async of`
    /// there reads as the head of an `async` arrow function whose `=>` is missing; after
    /// `for await (` only `let` is excluded (`for await ( [lookahead ≠ let]
    /// LeftHandSideExpression of ...`), so `async` before `of` is an identifier there. A
    /// `for await` at the top level of a module sets [[HasTLA]] ([`Parser::await_at_top_level`]).
    fn for_head(&mut self, id: StmtId) -> R<bool> {
        self.enter()?;
        self.advance()?;
        let awaits = self.awaits && self.is_name("await");
        if awaits {
            self.await_at_top_level();
            self.advance()?;
        }
        self.expect(Punct::LParen)?;
        if self.for_head_declares()? {
            let kind = self.declaration_kind();
            let declaration = self.start();
            self.hold_using(kind, declaration);
            self.declaration_keyword(kind)?;
            self.set_for_init(id, ForInit::Var(kind, Vec::new()));
            self.var_declarations(id, true)?;
        } else if !self.is(Punct::Semicolon) {
            let let_first = self.is_name("let");
            let e = match self.async_before_of(awaits)? {
                Some(e) => e,
                None => self.expression(true)?,
            };
            self.set_for_init(id, ForInit::Expression(e));
            if let_first && self.is_name("of") {
                let at = self.expr_span(e);
                return self.fail_at("let may not start the target of a for-of statement", at);
            }
        }
        self.leave();
        Ok(awaits)
    }

    /// After `for await (`, the token `async` written without an escape and followed by `of`:
    /// the IdentifierReference `async`, the target of a for-await-of. `None` anywhere else.
    #[inline(never)]
    fn async_before_of(&mut self, awaits: bool) -> R<Option<ExprId>> {
        if !awaits || !self.is_name("async") {
            return Ok(None);
        }
        let next = self.peek()?;
        if next.escaped || !matches!(&next.kind, TokenKind::Name(n) if n == "of") {
            return Ok(None);
        }
        let start = self.start();
        let name = self.charged(super::copy_name(self.m, "async"))?;
        self.advance()?;
        Ok(Some(self.make(Expr::Identifier(name), start)?))
    }

    /// Sets the `init` of the `for` statement `id`: an expression, or an empty declaration list.
    #[inline(never)]
    fn set_for_init(&mut self, id: StmtId, head: ForInit) {
        if let Some(Stmt::For(f)) = self.stmt_mut(id) {
            f.init = Some(head);
        }
    }

    fn has_for_init(&self, id: StmtId) -> bool {
        matches!(
            self.ast.stmt(id).map(|n| &n.stmt),
            Some(Stmt::For(f)) if f.init.is_some()
        )
    }

    /// Whether the head of a `for` starts with a declaration: `var`, `const`, or `let` before a
    /// name or a binding pattern (`#sec-for-statement`); a `let` before anything else is an
    /// identifier. `using` before a name on its line, and `await using` before one where
    /// `await` is a keyword, start one too (`ForDeclaration[+Using]`,
    /// `#sec-for-in-and-for-of-statements`), but `using of` is no declaration before anything
    /// that makes `of` the token of a for-of (`[lookahead ≠ using of]`): the head of
    /// `for (using of of [0])` is the expression `using`.
    #[inline(never)]
    fn for_head_declares(&mut self) -> R<bool> {
        if self.is_keyword(Keyword::Var) || self.is_keyword(Keyword::Const) {
            return Ok(true);
        }
        if self.is_name("let") {
            let next = self.peek()?;
            return Ok(starts_binding(&next.kind));
        }
        if self.is_name("using") {
            return self.using_head_declares();
        }
        if self.is_name("await") {
            let after_await = is_using_after_await(self.peek()?);
            if after_await && self.await_using_follows()? {
                if !self.awaits {
                    return self.fail_here(AWAIT_USING_OUTSIDE_ASYNC);
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the `using` at the current token, in a `for` head, starts a declaration. A name
    /// after it on its line does, but `of`: `using of` declares `of` only when a `=`, `;` or `,`
    /// follows, as `for (using of = null;;)` does, and is the expression `using` before a
    /// for-of's `of` otherwise.
    #[inline(never)]
    fn using_head_declares(&mut self) -> R<bool> {
        let next = self.peek()?;
        if !starts_using_binding(next) {
            return Ok(false);
        }
        let is_of = !next.escaped && matches!(&next.kind, TokenKind::Name(n) if n == "of");
        if !is_of {
            return Ok(true);
        }
        let third = self.peek_second()?;
        Ok(matches!(
            third.kind,
            TokenKind::Punct(Punct::Eq | Punct::Semicolon | Punct::Comma)
        ))
    }

    /// Sets a part of the loop `id` once it is parsed.
    #[inline(never)]
    fn set_loop_part(&mut self, id: StmtId, part: LoopPart) {
        match (self.stmt_mut(id), part) {
            (Some(Stmt::For(f)), LoopPart::Test(e)) => f.test = e,
            (Some(Stmt::For(f)), LoopPart::Update(e)) => f.update = e,
            (Some(Stmt::ForIn(f)), LoopPart::Object(e)) => f.object = e,
            (Some(Stmt::For(f)), LoopPart::Body(s)) => f.body = s,
            (Some(Stmt::ForIn(f)), LoopPart::Body(s)) => f.body = s,
            _ => {}
        }
    }

    /// The rest of `for ( head ; test ; update ) Statement` from the first `;`.
    fn for_rest(&mut self, id: StmtId) -> R<()> {
        self.enter()?;
        self.expect(Punct::Semicolon)?;
        let test = self.optional_expression(Punct::Semicolon)?;
        self.set_loop_part(id, LoopPart::Test(test));
        self.expect(Punct::Semicolon)?;
        let update = self.optional_expression(Punct::RParen)?;
        self.set_loop_part(id, LoopPart::Update(update));
        self.expect(Punct::RParen)?;
        let body = self.statement(Place::Statement)?;
        self.set_loop_part(id, LoopPart::Body(body));
        self.leave();
        Ok(())
    }

    /// An `Expression` unless the token `end` stands at the current position.
    fn optional_expression(&mut self, end: Punct) -> R<Option<ExprId>> {
        if self.is(end) {
            return Ok(None);
        }
        Ok(Some(self.expression(false)?))
    }

    /// Turns the `for` statement `id`, whose head is followed by `in` or `of`, into a for-in or
    /// a for-of statement: one declarator without an initializer, or an expression that is no
    /// literal pattern. A for-of head has no initializer, in any code
    /// (`#sec-for-in-and-for-of-statements`); Annex B's is a for-in's, of a `var` of a name in
    /// non-strict code ([`ForInTarget::VarInit`]).
    fn for_in_head(&mut self, id: StmtId, start: Span, iteration: IterationKind) -> R<()> {
        let init = match self.stmt_mut(id) {
            Some(Stmt::For(f)) => f.init.take(),
            _ => None,
        };
        let target = match init {
            Some(ForInit::Var(kind, mut declarators)) if declarators.len() == 1 => {
                let Some(d) = declarators.pop() else {
                    return self.unexpected();
                };
                // The emptied list goes; its capacity is credited.
                self.m.release(declarators);
                // `ForDeclaration[~Using]` of a for-in: it has no `using` declaration.
                if kind.is_using() && iteration == IterationKind::Enumerate {
                    self.m.release(d);
                    return self.fail_at(
                        format!("for-in cannot declare with {}", kind.keywords()),
                        start,
                    );
                }
                if let Some(init) = d.init {
                    // Annex B allows an initializer only for a `var` of a name in non-strict
                    // code (`#sec-initializers-in-forin-statement-heads`).
                    let pattern = d.target.pattern().is_some();
                    if iteration != IterationKind::Enumerate {
                        self.m.release(d);
                        return self.fail_at("initializer in a for-of head", start);
                    }
                    if self.strict || kind.is_lexical() || pattern {
                        self.m.release(d);
                        return self.fail_at("initializer in a for-in head", start);
                    }
                    ForInTarget::VarInit(d.target, init)
                } else {
                    ForInTarget::Var(kind, d.target)
                }
            }
            Some(ForInit::Expression(e)) => {
                if self.is_literal_pattern(e) {
                    self.assignment_pattern(e)?;
                }
                ForInTarget::Expression(e)
            }
            _ => return self.unexpected(),
        };
        // The record of the for-in is boxed and charged first; the record of the `for` it
        // replaces is freed and credited.
        let record = self.m.boxed(ForInStmt {
            target,
            object: ExprId(u32::MAX),
            body: StmtId(u32::MAX),
            iteration,
        });
        let record = self.charged(record)?;
        if let Some(s) = self.stmt_mut(id) {
            *s = Stmt::ForIn(record);
            self.m.credit(size_of::<ForStmt>());
        }
        Ok(())
    }

    /// The rest of `for ( target in Expression ) Statement` from `in`, or of
    /// `for ( target of AssignmentExpression ) Statement` from `of`.
    fn for_in_rest(&mut self, id: StmtId, iteration: IterationKind) -> R<()> {
        self.enter()?;
        self.advance()?;
        let object = match iteration {
            IterationKind::Enumerate => self.expression(false)?,
            IterationKind::Iterate | IterationKind::AsyncIterate => self.assignment(false)?,
        };
        self.set_loop_part(id, LoopPart::Object(object));
        self.expect(Punct::RParen)?;
        let body = self.statement(Place::Statement)?;
        self.set_loop_part(id, LoopPart::Body(body));
        self.leave();
        Ok(())
    }

    fn return_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let value = self.return_value()?;
        let s = self.make_stmt(Stmt::Return(value), start)?;
        self.leave();
        Ok(s)
    }

    /// The operand of `return` and the `;` after it: a restricted production, so an operand on the
    /// next line is a statement of its own.
    fn return_value(&mut self) -> R<Option<ExprId>> {
        if self.functions == 0 {
            return self.fail_here("return outside of a function");
        }
        self.advance()?;
        if self.ends_statement_here() {
            self.semicolon()?;
            return Ok(None);
        }
        let e = self.expression(false)?;
        self.semicolon()?;
        Ok(Some(e))
    }

    fn throw_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        self.advance()?;
        if self.tok.newline_before {
            return self.fail_here("line terminator after throw");
        }
        let e = self.expression(false)?;
        self.semicolon()?;
        let s = self.make_stmt(Stmt::Throw(e), start)?;
        self.leave();
        Ok(s)
    }

    fn switch_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.reserve_stmt(Stmt::Switch {
            discriminant: ExprId(u32::MAX),
            cases: Vec::new(),
        });
        let d = self.condition()?;
        if let Some(Stmt::Switch { discriminant, .. }) = self.stmt_mut(id) {
            *discriminant = d;
        }
        self.expect(Punct::LBrace)?;
        while !self.eat(Punct::RBrace)? {
            self.case_clause(id)?;
        }
        let id = self.complete_stmt(id, start)?;
        self.leave();
        Ok(id)
    }

    /// One `case` or `default` clause of the switch `id`.
    fn case_clause(&mut self, id: StmtId) -> R<()> {
        self.enter()?;
        self.case_head(id)?;
        while self.case_goes_on()? {
            self.direct = Direct::Case;
            let s = self.statement(Place::Block)?;
            self.append(id, List::Case, s)?;
        }
        let end = self.prev_end;
        if let Some(Stmt::Switch { cases, .. }) = self.stmt_mut(id)
            && let Some(c) = cases.last_mut()
        {
            c.span.end = end.max(c.span.start);
        }
        self.leave();
        Ok(())
    }

    /// `case Expression :` or `default :`, appended to the cases of `id`; a second `default` is
    /// an error.
    fn case_head(&mut self, id: StmtId) -> R<()> {
        self.enter()?;
        let span = self.start();
        let test = if self.is_keyword(Keyword::Case) {
            self.advance()?;
            Some(self.expression(false)?)
        } else if self.is_keyword(Keyword::Default) {
            let twice = matches!(
                self.ast.stmt(id).map(|n| &n.stmt),
                Some(Stmt::Switch { cases, .. }) if cases.iter().any(|c| c.test.is_none())
            );
            if twice {
                return self.fail_here("more than one default clause in a switch");
            }
            self.advance()?;
            None
        } else {
            return self.unexpected();
        };
        self.expect(Punct::Colon)?;
        let m = self.m;
        let pushed = match self.stmt_mut(id) {
            Some(Stmt::Switch { cases, .. }) => m.push(
                cases,
                SwitchCase {
                    test,
                    body: Vec::new(),
                    span,
                },
            ),
            _ => Ok(()),
        };
        self.charged(pushed)?;
        self.leave();
        Ok(())
    }

    /// Whether a statement of the current clause follows.
    fn case_goes_on(&mut self) -> R<bool> {
        if self.is(Punct::RBrace)
            || self.is_keyword(Keyword::Case)
            || self.is_keyword(Keyword::Default)
        {
            return Ok(false);
        }
        if self.at_eof() {
            return self.unexpected();
        }
        Ok(true)
    }

    /// `try Block Catch`, `try Block Finally` and `try Block Catch Finally`. The node is built and
    /// checked by leaf helpers, so the frame that stays on the stack while the blocks are parsed
    /// holds little more than the id.
    fn try_statement(&mut self) -> R<StmtId> {
        self.enter()?;
        let start = self.start();
        let id = self.reserve_try()?;
        self.statement_list(id, List::Try)?;
        if self.is_keyword(Keyword::Catch) {
            self.catch_parameter(id)?;
            self.statement_list(id, List::Catch)?;
        }
        if self.finally_keyword(id)? {
            self.statement_list(id, List::Finally)?;
        }
        let id = self.complete_try(id, start)?;
        self.leave();
        Ok(id)
    }

    /// Reserves the node of the `try` at the current token and consumes the keyword.
    #[inline(never)]
    fn reserve_try(&mut self) -> R<StmtId> {
        let record = self.charged(self.m.boxed(TryStmt {
            block: Vec::new(),
            handler: None,
            finalizer: None,
        }))?;
        let id = self.reserve_stmt(Stmt::Try(record));
        self.advance()?;
        Ok(id)
    }

    /// Consumes `finally` and opens the finalizer of `id`; false when the current token is not
    /// `finally`.
    #[inline(never)]
    fn finally_keyword(&mut self, id: StmtId) -> R<bool> {
        if !self.is_keyword(Keyword::Finally) {
            return Ok(false);
        }
        self.advance()?;
        if let Some(Stmt::Try(t)) = self.stmt_mut(id) {
            t.finalizer = Some(Vec::new());
        }
        Ok(true)
    }

    /// Completes the `try` statement `id`, which needs a `catch` or a `finally`.
    #[inline(never)]
    fn complete_try(&mut self, id: StmtId, start: Span) -> R<StmtId> {
        let complete = matches!(
            self.ast.stmt(id).map(|n| &n.stmt),
            Some(Stmt::Try(t)) if t.handler.is_some() || t.finalizer.is_some()
        );
        if !complete {
            return self.unexpected();
        }
        self.complete_stmt(id, start)
    }

    /// `catch ( BindingIdentifier )` or `catch` alone (`#sec-try-statement`), recorded as the
    /// handler of `id`.
    #[inline(never)]
    fn catch_parameter(&mut self, id: StmtId) -> R<()> {
        self.advance()?;
        if self.is(Punct::LBrace) {
            return self.set_catch(id, None);
        }
        self.expect(Punct::LParen)?;
        // The frame stays on the stack while a pattern is read, so it holds only ids.
        let pattern = self.pattern_literal()?;
        self.catch_binding(id, pattern)
    }

    /// The `CatchParameter` of the `catch` clause of the try statement `id`: the pattern read,
    /// or the `BindingIdentifier` at the current token; then its `)`.
    #[inline(never)]
    fn catch_binding(&mut self, id: StmtId, pattern: Option<ExprId>) -> R<()> {
        let param = self.binding_target(pattern, PatternKind::Initialize)?;
        if let Err(stop) = self.expect(Punct::RParen) {
            self.m.release(param);
            return Err(stop);
        }
        self.set_catch(id, Some(param))
    }

    /// The `catch` clause of the try statement `id`, with the parameter `param`.
    #[inline(never)]
    fn set_catch(&mut self, id: StmtId, param: Option<BindingTarget>) -> R<()> {
        match self.stmt_mut(id) {
            Some(Stmt::Try(t)) => {
                t.handler = Some(CatchClause {
                    param,
                    body: Vec::new(),
                });
            }
            _ => self.m.release(param),
        }
        Ok(())
    }
}

/// Which statement list of a node [`Parser::append`] adds to.
#[derive(Clone, Copy)]
enum List {
    Block,
    Try,
    Catch,
    Finally,
    Case,
}

/// A part of a loop, set once parsed.
#[derive(Clone, Copy)]
enum LoopPart {
    Test(Option<ExprId>),
    Update(Option<ExprId>),
    Object(ExprId),
    Body(StmtId),
}

//! The Module goal (16.2, `#sec-modules`, slice 11): a module is strict mode code from its start
//! (`#sec-strict-mode-code`), has the grammar's [Await] set at its top level and no `return`
//! there (`StatementListItem[~Yield, +Await, ~Return]`), and no HTML-like comments
//! (`#sec-html-like-comments`). Its items are ImportDeclarations (`#sec-imports`: a default
//! binding, a namespace import, named imports, or the specifier alone, each with a WithClause of
//! attributes), ExportDeclarations (`#sec-exports`: `export var|let|const`, a function, `async`
//! function, generator, async generator or class declaration, `export default` of a
//! HoistableDeclaration, a ClassDeclaration, either without a name, or an AssignmentExpression,
//! `export { a as b }` with or without a FromClause, `export *` and `export * as ns`), and
//! StatementListItems, which `parser/statement.rs` reads as it reads those of a script.
//!
//! No construct of this file is held ([`Parser::hold`], `HOLDS`) any more: a namespace import,
//! `import * as` and `export * as ns from`, was held until `story:module-namespace-objects`,
//! and top-level `await`, which sets [[HasTLA]] (`parser/mod.rs`,
//! [`Parser::await_at_top_level`]), until `story:top-level-await`. An ImportCall in a module is
//! held as in a script (`parser/expression.rs`) until `story:dynamic-import`.
//!
//! After the early errors (`early.rs`, `check_module`), [`module_entries`] computes the lists of
//! ParseModule (`#sec-parsemodule`) from the items once: ModuleRequests
//! (`#sec-static-semantics-modulerequests`, each request once by ModuleRequestsEqual), the
//! ImportEntries (`#sec-static-semantics-importentries`) and the ExportEntries
//! (`#sec-static-semantics-exportentries`) sorted into local, indirect and star export entries.
//! Every list, string and lookup is charged to the meter before it grows, and every loop over
//! the items or the entries visits the meter once per element.

use super::statement::{Place, starts_binding};
use super::{Parser, R, Stop};
use crate::ast::{
    Ast, ExportDeclaration, ExportEntry, ExportImportName, ExportSpecifier, FromClause,
    ImportAttribute, ImportDeclaration, ImportEntry, ImportName, ImportSpecifier, ModuleExportName,
    ModuleItem, ModuleRequest, Name, Span, Stmt, StmtId, WithEntry,
};
use crate::early;
use crate::error::SyntaxError;
use crate::ledger::{HeapBytes, Meter, Stop as Halt, map_entry_bytes};
use crate::token::{Keyword, Punct, TokenKind};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// The name ExportEntries give the value of an anonymous `export default`
/// (`#sec-exports-static-semantics-exportentries`).
const DEFAULT_LOCAL: &str = "*default*";

/// What a parse in the Module goal produced: the tree, the items in source order, the
/// statements of the module in source order (each StatementListItem and the statement each
/// `export` holds, [`ExportDeclaration::statement`]), [[HasTLA]], and the refusal the parse held
/// back to its end, or none.
pub(crate) struct ParsedModule {
    pub ast: Ast,
    pub items: Vec<ModuleItem>,
    pub body: Vec<StmtId>,
    pub top_level_await: bool,
    pub held: Option<SyntaxError>,
}

/// Parses `source` as a `Module` (`#sec-modules`) with nesting limit `max`, charged to `m`.
pub(crate) fn parse_module(
    source: &[u16],
    max: u32,
    m: &Meter<'_>,
) -> Result<ParsedModule, SyntaxError> {
    let mut parser = Parser::new(source, max, m);
    parser.lexer.module = true;
    parser.module = true;
    parser.strict = true;
    parser.awaits = true;
    match parser.module_body() {
        Ok((items, body)) => Ok(ParsedModule {
            ast: parser.finish_parse(),
            items,
            body,
            top_level_await: parser.top_level_await,
            held: parser.held.take(),
        }),
        Err(Stop) => Err(parser.into_error()),
    }
}

impl<'a, 'm> Parser<'a, 'm> {
    /// `Module : ModuleBody?`, `ModuleItemList`: the items, and the statements of the module.
    fn module_body(&mut self) -> R<(Vec<ModuleItem>, Vec<StmtId>)> {
        let mut items = Vec::new();
        let mut body = Vec::new();
        if self.src.is_empty() {
            return Ok((items, body));
        }
        self.enter()?;
        self.advance()?;
        while !self.at_eof() {
            let item = self.module_item(&mut body)?;
            self.push_item(&mut items, item)?;
        }
        self.leave();
        Ok((items, body))
    }

    /// One ModuleItem; a statement it holds is appended to `body`. An `import` before `(` or
    /// `.` starts an expression statement.
    fn module_item(&mut self, body: &mut Vec<StmtId>) -> R<ModuleItem> {
        if self.is_keyword(Keyword::Import) && !self.import_starts_expression()? {
            return Ok(ModuleItem::Import(self.import_declaration()?));
        }
        if self.is_keyword(Keyword::Export) {
            let export = self.export_declaration()?;
            if let Some(s) = export.statement() {
                self.push_item(body, s)?;
            }
            return Ok(ModuleItem::Export(export));
        }
        let s = self.statement(Place::Body)?;
        self.push_item(body, s)?;
        Ok(ModuleItem::Stmt(s))
    }

    /// Whether the `import` at the current token is followed by `(` or `.`.
    #[inline(never)]
    fn import_starts_expression(&mut self) -> R<bool> {
        let next = self.peek()?;
        Ok(matches!(
            next.kind,
            TokenKind::Punct(Punct::LParen) | TokenKind::Punct(Punct::Dot)
        ))
    }

    /// The contextual keyword `name` (`from`, `as`), written without an escape, or the grammar
    /// error at the current token.
    #[inline(never)]
    fn expect_name(&mut self, name: &str) -> R<()> {
        if self.is_name(name) {
            return self.advance();
        }
        self.unexpected()
    }

    /// The SV of the StringLiteral at the current token, charged; a legacy octal escape or `\8`
    /// and `\9` in it is the early error of strict mode code (`#sec-string-literals-early-errors`),
    /// which a module is.
    #[inline(never)]
    fn module_string(&mut self) -> R<Vec<u16>> {
        let m = self.m;
        let (copied, message) = match &self.tok.kind {
            TokenKind::String(s) if s.legacy_octal_escape => (None, early::LEGACY_OCTAL_ESCAPE),
            TokenKind::String(s) if s.non_octal_decimal_escape => {
                (None, early::NON_OCTAL_DECIMAL_ESCAPE)
            }
            TokenKind::String(s) => (Some(m.copy(&s.value)), ""),
            _ => (None, ""),
        };
        let Some(copied) = copied else {
            if message.is_empty() {
                return self.unexpected();
            }
            return self.fail_here(message);
        };
        let value = self.charged(copied)?;
        self.advance()?;
        Ok(value)
    }

    /// A ModuleExportName (`#sec-modules`): an IdentifierName, a reserved word included, or a
    /// StringLiteral.
    #[inline(never)]
    fn module_export_name(&mut self) -> R<ModuleExportName> {
        let start = self.start();
        if matches!(self.tok.kind, TokenKind::String(_)) {
            let value = self.module_string()?;
            let span = self.finish(start);
            return Ok(ModuleExportName::String { value, span });
        }
        let m = self.m;
        let copied = match &self.tok.kind {
            TokenKind::Name(n) => m.string(n),
            TokenKind::Keyword(k) => m.string(k.as_str()),
            _ => return self.unexpected(),
        };
        let name = self.charged(copied)?;
        self.advance()?;
        let span = self.finish(start);
        Ok(ModuleExportName::Identifier(Name { name, span }))
    }

    /// `ImportDeclaration : import ImportClause FromClause WithClause? ;` or `import
    /// ModuleSpecifier WithClause? ;` (`#sec-imports`), at the current `import`.
    fn import_declaration(&mut self) -> R<ImportDeclaration> {
        let start = self.start();
        self.advance()?;
        let mut declaration = ImportDeclaration {
            default: None,
            namespace: None,
            named: Vec::new(),
            from: FromClause {
                specifier: Vec::new(),
                with: Vec::new(),
                span: start,
            },
            span: start,
        };
        if !matches!(self.tok.kind, TokenKind::String(_)) {
            if matches!(self.tok.kind, TokenKind::Name(_)) {
                declaration.default = Some(self.binding_identifier()?);
                if self.eat(Punct::Comma)? {
                    self.namespace_or_named_imports(&mut declaration)?;
                }
            } else {
                self.namespace_or_named_imports(&mut declaration)?;
            }
            self.expect_name("from")?;
        }
        declaration.from = self.module_specifier()?;
        self.semicolon()?;
        declaration.span = self.finish(start);
        Ok(declaration)
    }

    /// `NameSpaceImport : * as ImportedBinding` or `NamedImports : { ImportsList? ,? }`.
    fn namespace_or_named_imports(&mut self, declaration: &mut ImportDeclaration) -> R<()> {
        if self.is(Punct::Star) {
            self.advance()?;
            self.expect_name("as")?;
            declaration.namespace = Some(self.binding_identifier()?);
            return Ok(());
        }
        self.expect(Punct::LBrace)?;
        while !self.eat(Punct::RBrace)? {
            let specifier = self.import_specifier()?;
            self.push_item(&mut declaration.named, specifier)?;
            if !self.eat(Punct::Comma)? {
                self.expect(Punct::RBrace)?;
                break;
            }
        }
        Ok(())
    }

    /// `ImportSpecifier : ImportedBinding` or `ModuleExportName as ImportedBinding`.
    fn import_specifier(&mut self) -> R<ImportSpecifier> {
        if matches!(self.tok.kind, TokenKind::Name(_)) {
            let next = self.peek()?;
            let as_follows = !next.escaped && matches!(&next.kind, TokenKind::Name(n) if n == "as");
            if !as_follows {
                let local = self.binding_identifier()?;
                let copied = self.m.string(&local.name);
                let name = self.charged(copied)?;
                let imported = ModuleExportName::Identifier(Name {
                    name,
                    span: local.span,
                });
                return Ok(ImportSpecifier { imported, local });
            }
        }
        let imported = self.module_export_name()?;
        self.expect_name("as")?;
        let local = self.binding_identifier()?;
        Ok(ImportSpecifier { imported, local })
    }

    /// `FromClause`'s ModuleSpecifier, or that of `import ModuleSpecifier`, at the current
    /// string, and the `WithClause : with { WithEntries? ,? }` after it, if any.
    fn module_specifier(&mut self) -> R<FromClause> {
        let start = self.start();
        let specifier = self.module_string()?;
        let span = self.finish(start);
        let mut clause = FromClause {
            specifier,
            with: Vec::new(),
            span,
        };
        if self.is_keyword(Keyword::With) {
            self.advance()?;
            self.expect(Punct::LBrace)?;
            while !self.eat(Punct::RBrace)? {
                let entry = self.with_entry()?;
                self.push_item(&mut clause.with, entry)?;
                if !self.eat(Punct::Comma)? {
                    self.expect(Punct::RBrace)?;
                    break;
                }
            }
        }
        Ok(clause)
    }

    /// `AttributeKey : StringLiteral`: the PropName of the key (an IdentifierName, a reserved
    /// word included, or the SV of a StringLiteral) and the SV of the value.
    #[inline(never)]
    fn with_entry(&mut self) -> R<WithEntry> {
        let start = self.start();
        let key = if matches!(self.tok.kind, TokenKind::String(_)) {
            self.module_string()?
        } else {
            let m = self.m;
            let copied = match &self.tok.kind {
                TokenKind::Name(n) => m.utf16(n),
                TokenKind::Keyword(k) => m.utf16(k.as_str()),
                _ => return self.unexpected(),
            };
            let key = self.charged(copied)?;
            self.advance()?;
            key
        };
        let span = self.finish(start);
        self.expect(Punct::Colon)?;
        let value = self.module_string()?;
        Ok(WithEntry { key, value, span })
    }

    /// An ExportDeclaration (`#sec-exports`) at the current `export`.
    fn export_declaration(&mut self) -> R<ExportDeclaration> {
        self.enter()?;
        let start = self.start();
        self.advance()?;
        let declaration = if self.is(Punct::Star) {
            self.export_star(start)?
        } else if self.is(Punct::LBrace) {
            self.export_named(start)?
        } else if self.is_keyword(Keyword::Default) {
            self.export_default()?
        } else {
            ExportDeclaration::Declaration(self.exported_declaration()?)
        };
        self.leave();
        Ok(declaration)
    }

    /// `export * FromClause WithClause? ;` or `export * as ModuleExportName FromClause
    /// WithClause? ;`, from the `*`.
    fn export_star(&mut self, start: Span) -> R<ExportDeclaration> {
        self.advance()?;
        if self.is_name("as") {
            self.advance()?;
            let name = self.module_export_name()?;
            self.expect_name("from")?;
            let from = self.module_specifier()?;
            self.semicolon()?;
            let span = self.finish(start);
            return Ok(ExportDeclaration::StarAs { name, from, span });
        }
        self.expect_name("from")?;
        let from = self.module_specifier()?;
        self.semicolon()?;
        let span = self.finish(start);
        Ok(ExportDeclaration::Star { from, span })
    }

    /// `export NamedExports FromClause WithClause? ;` or `export NamedExports ;`, from the `{`.
    fn export_named(&mut self, start: Span) -> R<ExportDeclaration> {
        let mut specifiers = Vec::new();
        self.expect(Punct::LBrace)?;
        while !self.eat(Punct::RBrace)? {
            let local = self.module_export_name()?;
            let exported = if self.is_name("as") {
                self.advance()?;
                Some(self.module_export_name()?)
            } else {
                None
            };
            self.push_item(&mut specifiers, ExportSpecifier { local, exported })?;
            if !self.eat(Punct::Comma)? {
                self.expect(Punct::RBrace)?;
                break;
            }
        }
        if self.is_name("from") {
            self.advance()?;
            let from = self.module_specifier()?;
            self.semicolon()?;
            let span = self.finish(start);
            return Ok(ExportDeclaration::NamedFrom {
                specifiers,
                from,
                span,
            });
        }
        self.semicolon()?;
        let span = self.finish(start);
        Ok(ExportDeclaration::Named { specifiers, span })
    }

    /// `export default` and a HoistableDeclaration or a ClassDeclaration, each of which may
    /// have no name (`[+Default]`), or an AssignmentExpression and its `;`, held as an
    /// expression statement; from the `default`. The lookahead of the third form excludes
    /// `function`, `async [no LineTerminator here] function` and `class`, which start the first
    /// two.
    fn export_default(&mut self) -> R<ExportDeclaration> {
        let span = self.start();
        self.advance()?;
        if self.is_keyword(Keyword::Function) || self.async_function_follows()? {
            self.default_declaration = true;
            let statement = self.function_declaration_statement()?;
            self.unnamed_default(statement);
            return Ok(ExportDeclaration::DefaultDeclaration { statement, span });
        }
        if self.is_keyword(Keyword::Class) {
            self.default_declaration = true;
            let statement = self.class_declaration_statement()?;
            self.unnamed_default(statement);
            return Ok(ExportDeclaration::DefaultDeclaration { statement, span });
        }
        let start = self.start();
        let e = self.assignment(false)?;
        self.semicolon()?;
        let statement = self.make_stmt(Stmt::Expression(e), start)?;
        Ok(ExportDeclaration::DefaultExpression { statement, span })
    }

    /// The declaration of `export default` that is the statement `s`, its name taken off when
    /// it has none: [`Parser::binding_identifier`] gave it an empty name, which no source can
    /// write and which owns no heap. The function or class then binds `*default*`.
    #[inline(never)]
    fn unnamed_default(&mut self, s: StmtId) {
        let function = match self.ast.stmt(s).map(|n| &n.stmt) {
            Some(Stmt::FunctionDeclaration(f)) => Some(*f),
            _ => None,
        };
        if let Some(f) = function {
            if let Some(f) = self.ast.functions.get_mut(f.0 as usize)
                && f.name.as_ref().is_some_and(|n| n.name.is_empty())
            {
                f.name = None;
            }
            return;
        }
        if let Some(Stmt::Class(class)) = self.stmt_mut(s)
            && class.name.as_ref().is_some_and(|n| n.name.is_empty())
        {
            class.name = None;
        }
    }

    /// Whether the current token is `async`, written without an escape, and `function` follows
    /// on the same line.
    #[inline(never)]
    fn async_function_follows(&mut self) -> R<bool> {
        if !self.is_name("async") {
            return Ok(false);
        }
        let next = self.peek()?;
        Ok(next.kind == TokenKind::Keyword(Keyword::Function) && !next.newline_before)
    }

    /// `export VariableStatement` or `export Declaration`: a `var`, `let` or `const`
    /// declaration, or a function, `async` function, generator, async generator or class
    /// declaration, at the token after `export`.
    fn exported_declaration(&mut self) -> R<StmtId> {
        if self.is_keyword(Keyword::Var) || self.is_keyword(Keyword::Const) {
            return self.var_statement();
        }
        if self.is_name("let") {
            let next = self.peek()?;
            if starts_binding(&next.kind) {
                return self.var_statement();
            }
            return self.unexpected();
        }
        if self.is_keyword(Keyword::Function) || self.async_function_follows()? {
            return self.function_declaration_statement();
        }
        if self.is_keyword(Keyword::Class) {
            return self.class_declaration_statement();
        }
        self.unexpected()
    }
}

/// The lists of ParseModule (`#sec-parsemodule`, steps 2 to 10) of a module with no early error.
#[derive(Default)]
pub(crate) struct Entries {
    pub requests: Vec<ModuleRequest>,
    pub imports: Vec<ImportEntry>,
    pub local: Vec<ExportEntry>,
    pub indirect: Vec<ExportEntry>,
    pub star: Vec<ExportEntry>,
}

/// The lists of ParseModule of the module whose items are `items`, every growth charged to `m`.
/// The early errors passed (every string name is well-formed, every attribute key is given once);
/// after a stop of the meter the lists hold what was made, and the entry answers the stop.
pub(crate) fn module_entries(ast: &Ast, items: &[ModuleItem], m: &Meter<'_>) -> Entries {
    let mut entries = Entries::default();
    // A stop leaves the lists as far as they were made; the entry answers it.
    let _ = fill_entries(ast, items, m, &mut entries);
    entries
}

fn fill_entries(
    ast: &Ast,
    items: &[ModuleItem],
    m: &Meter<'_>,
    entries: &mut Entries,
) -> Result<(), Halt> {
    let which = requests(items, m, &mut entries.requests)?;
    let answer = fill_import_and_export_entries(ast, items, &which, m, entries);
    m.release(which);
    answer
}

/// ModuleRequests (`#sec-static-semantics-modulerequests`) into `requests`: the ModuleRequest
/// Record of each item with a FromClause, in source order, kept when no record before it is
/// ModuleRequestsEqual to it (`#sec-modulerequestsequal`: the same specifier and the same
/// attributes as a set, which sorted by key and each key once are the same list). Answers, for
/// each item with a FromClause in source order, the index of its request.
fn requests(
    items: &[ModuleItem],
    m: &Meter<'_>,
    requests: &mut Vec<ModuleRequest>,
) -> Result<Vec<usize>, Halt> {
    for item in items {
        m.visit()?;
        if let Some(from) = item.from() {
            let request = request_of(from, m)?;
            m.push(requests, request)?;
        }
    }
    let mut which = m.with_capacity(requests.len())?;
    let mut first = m.with_capacity(requests.len())?;
    let entry = map_entry_bytes::<&ModuleRequest, usize>();
    let mut index: BTreeMap<&ModuleRequest, usize> = BTreeMap::new();
    let mut answer = Ok(());
    for request in requests.iter() {
        if let Err(stop) = m.visit() {
            answer = Err(stop);
            break;
        }
        match index.get(request) {
            Some(&r) => {
                which.push(r);
                first.push(false);
            }
            None => {
                if let Err(stop) = m.charge(entry) {
                    answer = Err(stop);
                    break;
                }
                let r = index.len();
                index.insert(request, r);
                which.push(r);
                first.push(true);
            }
        }
    }
    m.credit(index.len().saturating_mul(entry));
    drop(index);
    if let Err(stop) = answer {
        m.release(first);
        m.release(which);
        return Err(stop);
    }
    let mut keep = first.iter();
    requests.retain(|request| {
        let kept = keep.next().copied().unwrap_or(false);
        if !kept {
            m.credit(request.heap_bytes());
        }
        kept
    });
    m.release(first);
    Ok(which)
}

/// The ModuleRequest Record of `from`: its specifier and WithClauseToAttributes
/// (`#sec-withclausetoattributes`), sorted by key as UTF-16 code units.
fn request_of(from: &FromClause, m: &Meter<'_>) -> Result<ModuleRequest, Halt> {
    let specifier = m.copy(&from.specifier)?;
    let mut attributes = m.with_capacity(from.with.len())?;
    for entry in &from.with {
        m.visit()?;
        let key = m.copy(&entry.key)?;
        let value = m.copy(&entry.value)?;
        attributes.push(ImportAttribute { key, value });
    }
    // In place: no buffer to charge; the keys are distinct, so no order of equal keys is lost.
    attributes.sort_unstable_by(|a: &ImportAttribute, b: &ImportAttribute| a.key.cmp(&b.key));
    Ok(ModuleRequest {
        specifier,
        attributes,
    })
}

/// The StringValue of `name`, charged: the IdentifierName, or the SV of the StringLiteral,
/// well-formed by the early errors.
fn string_value(name: &ModuleExportName, m: &Meter<'_>) -> Result<String, Halt> {
    match name {
        ModuleExportName::Identifier(name) => m.string(&name.name),
        ModuleExportName::String { value, .. } => {
            let decoded = || {
                char::decode_utf16(value.iter().copied())
                    .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            };
            let bytes: usize = decoded().map(char::len_utf8).sum();
            let mut text = m.string_with_capacity(bytes)?;
            // The capacity holds every character: no push grows the string.
            text.extend(decoded());
            Ok(text)
        }
    }
}

/// The ImportEntries (`#sec-static-semantics-importentries`) and the ExportEntries
/// (`#sec-static-semantics-exportentries`) of `items`, `which` the index of the request of each
/// item with a FromClause, the export entries sorted as ParseModule sorts them (steps 9 and 10).
fn fill_import_and_export_entries(
    ast: &Ast,
    items: &[ModuleItem],
    which: &[usize],
    m: &Meter<'_>,
    entries: &mut Entries,
) -> Result<(), Halt> {
    let mut requests = which.iter().copied();
    for item in items {
        m.visit()?;
        let request = match item.from() {
            Some(_) => requests.next().unwrap_or(0),
            None => continue,
        };
        let ModuleItem::Import(declaration) = item else {
            continue;
        };
        if let Some(local) = &declaration.default {
            let entry = ImportEntry {
                module_request: request,
                import_name: ImportName::Name(m.string("default")?),
                local_name: m.string(&local.name)?,
            };
            m.push(&mut entries.imports, entry)?;
        }
        if let Some(local) = &declaration.namespace {
            let entry = ImportEntry {
                module_request: request,
                import_name: ImportName::Namespace,
                local_name: m.string(&local.name)?,
            };
            m.push(&mut entries.imports, entry)?;
        }
        for specifier in &declaration.named {
            m.visit()?;
            let entry = ImportEntry {
                module_request: request,
                import_name: ImportName::Name(string_value(&specifier.imported, m)?),
                local_name: m.string(&specifier.local.name)?,
            };
            m.push(&mut entries.imports, entry)?;
        }
    }
    // ImportedLocalNames, to find the import entry of an exported binding (step 10.a.ii).
    let entry = map_entry_bytes::<&str, usize>();
    let mut imported: BTreeMap<&str, usize> = BTreeMap::new();
    let mut answer = Ok(());
    for (i, import) in entries.imports.iter().enumerate() {
        if let Err(stop) = m.visit().and_then(|()| m.charge(entry)) {
            answer = Err(stop);
            break;
        }
        imported.insert(import.local_name.as_str(), i);
    }
    let exports = Exports {
        ast,
        imports: &entries.imports,
        imported: &imported,
        m,
    };
    let mut lists = (Vec::new(), Vec::new(), Vec::new());
    if answer.is_ok() {
        answer = exports.fill(items, which, &mut lists);
    }
    m.credit(imported.len().saturating_mul(entry));
    drop(imported);
    (entries.local, entries.indirect, entries.star) = lists;
    answer
}

/// The ExportEntries of a module and the import entries they are sorted against.
struct Exports<'e, 'm> {
    ast: &'e Ast,
    imports: &'e [ImportEntry],
    imported: &'e BTreeMap<&'e str, usize>,
    m: &'e Meter<'m>,
}

type Lists = (Vec<ExportEntry>, Vec<ExportEntry>, Vec<ExportEntry>);

impl Exports<'_, '_> {
    /// The ExportEntries of `items` in source order into the local, indirect and star lists of
    /// `lists`, as ParseModule sorts them (`#sec-parsemodule`, step 10).
    fn fill(&self, items: &[ModuleItem], which: &[usize], lists: &mut Lists) -> Result<(), Halt> {
        let m = self.m;
        let mut requests = which.iter().copied();
        for item in items {
            m.visit()?;
            let request = item.from().map(|_| requests.next().unwrap_or(0));
            let ModuleItem::Export(declaration) = item else {
                continue;
            };
            match declaration {
                ExportDeclaration::Star { .. } => {
                    let entry = ExportEntry {
                        export_name: None,
                        module_request: request,
                        import_name: Some(ExportImportName::AllButDefault),
                        local_name: None,
                    };
                    m.push(&mut lists.2, entry)?;
                }
                ExportDeclaration::StarAs { name, .. } => {
                    let entry = ExportEntry {
                        export_name: Some(string_value(name, m)?),
                        module_request: request,
                        import_name: Some(ExportImportName::Namespace),
                        local_name: None,
                    };
                    m.push(&mut lists.1, entry)?;
                }
                ExportDeclaration::NamedFrom { specifiers, .. } => {
                    for specifier in specifiers {
                        m.visit()?;
                        let entry = ExportEntry {
                            export_name: Some(string_value(specifier.exported(), m)?),
                            module_request: request,
                            import_name: Some(ExportImportName::Name(string_value(
                                &specifier.local,
                                m,
                            )?)),
                            local_name: None,
                        };
                        m.push(&mut lists.1, entry)?;
                    }
                }
                ExportDeclaration::Named { specifiers, .. } => {
                    for specifier in specifiers {
                        m.visit()?;
                        self.named(specifier, lists)?;
                    }
                }
                ExportDeclaration::Declaration(statement) => {
                    for name in self.ast.declared_names(*statement) {
                        m.visit()?;
                        self.local(&name.name, &name.name, lists)?;
                    }
                }
                ExportDeclaration::DefaultDeclaration { statement, .. } => {
                    let local = self
                        .ast
                        .declared_names(*statement)
                        .next()
                        .map_or(DEFAULT_LOCAL, |name| name.name.as_str());
                    self.local("default", local, lists)?;
                }
                ExportDeclaration::DefaultExpression { .. } => {
                    self.local("default", DEFAULT_LOCAL, lists)?;
                }
            }
        }
        Ok(())
    }

    /// A local export entry: [[ModuleRequest]] and [[ImportName]] null. The binding of an
    /// export declaration is never an import (that would be a duplicate lexical declaration).
    fn local(&self, export_name: &str, local_name: &str, lists: &mut Lists) -> Result<(), Halt> {
        let m = self.m;
        let entry = ExportEntry {
            export_name: Some(m.string(export_name)?),
            module_request: None,
            import_name: None,
            local_name: Some(m.string(local_name)?),
        };
        m.push(&mut lists.0, entry)
    }

    /// The entry of `export { local as exported }` with no FromClause: a local export entry, or,
    /// when `local` is an imported binding, the entry rewritten to re-export what the import
    /// names from its module (`#sec-parsemodule`, step 10.a.ii).
    fn named(&self, specifier: &ExportSpecifier, lists: &mut Lists) -> Result<(), Halt> {
        let m = self.m;
        let local = string_value(&specifier.local, m)?;
        let import = self
            .imported
            .get(local.as_str())
            .and_then(|&i| self.imports.get(i));
        let Some(import) = import else {
            let entry = ExportEntry {
                export_name: Some(string_value(specifier.exported(), m)?),
                module_request: None,
                import_name: None,
                local_name: Some(local),
            };
            return m.push(&mut lists.0, entry);
        };
        m.release(local);
        let import_name = match &import.import_name {
            ImportName::Name(name) => ExportImportName::Name(m.string(name)?),
            ImportName::Namespace => ExportImportName::Namespace,
        };
        let entry = ExportEntry {
            export_name: Some(string_value(specifier.exported(), m)?),
            module_request: Some(import.module_request),
            import_name: Some(import_name),
            local_name: None,
        };
        m.push(&mut lists.1, entry)
    }
}

#[cfg(test)]
mod tests {
    use std::string::ToString;
    use std::vec;
    use std::vec::Vec;

    use crate::ast::{ExportEntry, ExportImportName, ImportEntry, ImportName};
    use crate::ledger::{Meter, Unlimited};

    /// [[HasTLA]] of ParseModule (`#sec-parsemodule`: the body Contains `await`): the parser sets
    /// the flag where it meets an AwaitExpression or a `for await` at the module's top level, and
    /// not inside an `async` function; nothing is held (`story:top-level-await`).
    #[test]
    fn the_top_level_await_flag_is_set_at_await_and_for_await() {
        for (text, expected) in [
            ("await 0;", true),
            ("for await (x of y);", true),
            ("async function f() { await 0; }", false),
            ("x = 1;", false),
        ] {
            let source: Vec<u16> = text.encode_utf16().collect();
            let mut ledger = Unlimited;
            let meter = Meter::new(&mut ledger);
            let Ok(parsed) = super::super::parse_module(&source, 100, &meter) else {
                panic!("{text:?} did not parse");
            };
            assert_eq!(parsed.top_level_await, expected, "{text:?}");
            assert!(parsed.held.is_none(), "{text:?}");
        }
    }

    fn indirect_namespace(export_name: &str, module_request: usize) -> ExportEntry {
        ExportEntry {
            export_name: Some(export_name.to_string()),
            module_request: Some(module_request),
            import_name: Some(ExportImportName::Namespace),
            local_name: None,
        }
    }

    /// The entries of the namespace forms, which the parse no longer holds: an imported
    /// namespace re-exported is an indirect entry with [[ImportName]] namespace (the pinned
    /// draft's ParseModule, step 10.a.ii), and `export * as` is one too.
    #[test]
    fn namespace_forms_yield_the_entries_of_the_draft() {
        let text = concat!(
            "import a, * as b from \"m\";\n",
            "export { b, b as c };\n",
            "export * as d from \"n\";\n",
            "export * as \"s\" from \"m\";\n",
            "export * as default from \"o\";\n",
        );
        let source: Vec<u16> = text.encode_utf16().collect();
        let mut ledger = Unlimited;
        let meter = Meter::new(&mut ledger);
        let Ok(parsed) = super::super::parse_module(&source, 100, &meter) else {
            panic!("did not parse");
        };
        assert!(parsed.held.is_none());
        let errors =
            crate::early::check_module(&parsed.ast, &parsed.items, &parsed.body, 100, &meter);
        assert!(errors.is_empty(), "{errors:?}");
        let entries = super::super::module_entries(&parsed.ast, &parsed.items, &meter);
        assert_eq!(entries.requests.len(), 3);
        assert_eq!(
            entries.imports,
            vec![
                ImportEntry {
                    module_request: 0,
                    import_name: ImportName::Name("default".to_string()),
                    local_name: "a".to_string(),
                },
                ImportEntry {
                    module_request: 0,
                    import_name: ImportName::Namespace,
                    local_name: "b".to_string(),
                },
            ]
        );
        assert!(entries.local.is_empty(), "{:?}", entries.local);
        assert!(entries.star.is_empty(), "{:?}", entries.star);
        assert_eq!(
            entries.indirect,
            vec![
                indirect_namespace("b", 0),
                indirect_namespace("c", 0),
                indirect_namespace("d", 1),
                indirect_namespace("s", 0),
                indirect_namespace("default", 2),
            ]
        );
    }

    /// [[HasTLA]] is "body Contains await": a computed key and a heritage of a class at the top
    /// level are in the body; a nested block too; an `async` arrow function is not.
    #[test]
    fn the_top_level_await_flag_follows_contains_await() {
        for (text, expected) in [
            ("{ await 0; }", true),
            ("class C { [await 0]() {} }", true),
            ("class C extends (await 0) {}", true),
            ("async () => await 0;", false),
            ("async function f() { for await (x of y); }", false),
            ("(async function () { await 0; });", false),
        ] {
            let source: Vec<u16> = text.encode_utf16().collect();
            let mut ledger = Unlimited;
            let meter = Meter::new(&mut ledger);
            let Ok(parsed) = super::super::parse_module(&source, 100, &meter) else {
                panic!("{text:?} did not parse");
            };
            assert_eq!(parsed.top_level_await, expected, "{text:?}");
        }
    }

    /// The module `text` as the parse answers it once its holds are lifted: the stories that
    /// lift them delete the hold calls only, so the tree and the flag are the parser's, and the
    /// entry analyses it as a module with nothing held. Both holds of this file are lifted (the
    /// namespace forms by `story:module-namespace-objects`, top-level `await` by
    /// `story:top-level-await`), so the parse holds nothing.
    fn lifted(text: &str) -> crate::Module {
        let source: Vec<u16> = text.encode_utf16().collect();
        let mut ledger = Unlimited;
        let meter = Meter::new(&mut ledger);
        let Ok(parsed) = super::super::parse_module(&source, 100, &meter) else {
            panic!("{text:?} did not parse");
        };
        let held = parsed.held.as_ref().map(|error| error.message.as_str());
        assert_eq!(held, None, "{text:?}");
        match crate::analyse_parsed_module(parsed, 100, &meter) {
            Ok(module) => module,
            Err(failure) => panic!("{text:?}: {failure:?}"),
        }
    }

    /// The module `text`, which holds nothing, as `parse_module` answers it.
    fn parsed(text: &str) -> crate::Module {
        let source: Vec<u16> = text.encode_utf16().collect();
        match crate::parse_module(&source, crate::ParseOptions { max_nesting: 100 }) {
            Ok(module) => module,
            Err(errors) => panic!("{text:?}: {errors:?}"),
        }
    }

    fn request(specifier: &str, attributes: &[(&str, &str)]) -> crate::ast::ModuleRequest {
        crate::ast::ModuleRequest {
            specifier: specifier.encode_utf16().collect(),
            attributes: attributes
                .iter()
                .map(|(k, v)| crate::ast::ImportAttribute {
                    key: k.encode_utf16().collect(),
                    value: v.encode_utf16().collect(),
                })
                .collect(),
        }
    }

    /// The three forms once held, top-level `await` with its hold lifted: the requests with their
    /// attributes, the entries, [[HasTLA]] in the module, the bindings and their spans.
    #[test]
    fn held_forms_answer_their_module_once_lifted() {
        use crate::ast::{ExportDeclaration, ModuleExportName, ModuleItem, Stmt};
        // A namespace import.
        let m = parsed("import * as ns from \"m\" with { type: \"json\" };\nns.x;");
        assert_eq!(m.requests, vec![request("m", &[("type", "json")])]);
        assert_eq!(
            m.import_entries,
            vec![ImportEntry {
                module_request: 0,
                import_name: ImportName::Namespace,
                local_name: "ns".to_string(),
            }]
        );
        assert!(m.local_export_entries.is_empty() && m.indirect_export_entries.is_empty());
        assert!(m.star_export_entries.is_empty());
        assert!(!m.top_level_await);
        assert_eq!(m.body.len(), 1);
        let [ModuleItem::Import(d), ModuleItem::Stmt(_)] = m.items.as_slice() else {
            panic!("{:?}", m.items);
        };
        assert!(d.default.is_none() && d.named.is_empty());
        let ns = d
            .namespace
            .as_ref()
            .map(|n| (n.name.as_str(), n.span.line, n.span.column));
        assert_eq!(ns, Some(("ns", 1, 13)));
        assert_eq!((d.span.start, d.span.line, d.span.column), (0, 1, 1));
        assert_eq!((d.from.span.line, d.from.span.column), (1, 21));
        assert_eq!(d.from.with.len(), 1);
        // `export * as` with attributes and a string name.
        let m = parsed(
            "export * as ns from \"m\" with { type: \"json\" };\nexport * as \"a b\" from \"m\";",
        );
        assert_eq!(
            m.requests,
            vec![request("m", &[("type", "json")]), request("m", &[])]
        );
        assert_eq!(
            m.indirect_export_entries,
            vec![indirect_namespace("ns", 0), indirect_namespace("a b", 1)]
        );
        assert!(m.import_entries.is_empty() && m.local_export_entries.is_empty());
        assert!(m.star_export_entries.is_empty() && m.body.is_empty());
        let [
            ModuleItem::Export(ExportDeclaration::StarAs { name, from, span }),
            ModuleItem::Export(ExportDeclaration::StarAs { name: second, .. }),
        ] = m.items.as_slice()
        else {
            panic!("{:?}", m.items);
        };
        let ModuleExportName::Identifier(n) = name else {
            panic!("{name:?}");
        };
        assert_eq!((n.name.as_str(), n.span.line, n.span.column), ("ns", 1, 13));
        assert_eq!((span.start, span.line, span.column), (0, 1, 1));
        assert_eq!(from.with.len(), 1);
        assert!(
            matches!(second, ModuleExportName::String { span, .. } if span.line == 2 && span.column == 13)
        );
        // Top-level `await`: [[HasTLA]] reaches the module.
        for text in [
            "await 0;",
            "for await (x of y);",
            "export const a = await 0;",
            "{ await 0; }",
        ] {
            let m = lifted(text);
            assert!(m.top_level_await, "{text:?}");
        }
        let m = lifted("await 0;");
        let [s] = m.body.as_slice() else {
            panic!("{:?}", m.body);
        };
        let Some(Stmt::Expression(e)) = m.ast.stmt(*s).map(|n| &n.stmt) else {
            panic!("not an expression statement");
        };
        assert!(matches!(
            m.ast.expr(*e).map(|n| &n.expr),
            Some(crate::ast::Expr::Await(_))
        ));
        // All three together.
        let m = lifted(concat!(
            "import * as ns from \"m\";\n",
            "export { ns as n2 };\n",
            "await ns;\n",
            "export * as e from \"m\" with { type: \"json\" };\n",
        ));
        assert!(m.top_level_await);
        assert_eq!(
            m.requests,
            vec![request("m", &[]), request("m", &[("type", "json")])]
        );
        assert_eq!(
            m.indirect_export_entries,
            vec![indirect_namespace("n2", 0), indirect_namespace("e", 1)]
        );
        assert!(m.local_export_entries.is_empty());
    }

    /// A held construct is refused at its first token: the `import` of an ImportCall, the one
    /// hold left in a module. Top-level `await` is no longer held (`story:top-level-await`): its
    /// sources parse, with [[HasTLA]]; a namespace import is no longer held either
    /// (`story:module-namespace-objects`).
    #[test]
    fn held_refusals_stand_at_the_first_token() {
        for text in [
            "x;\n  await 0;",
            "for await (x of y);",
            "if (x) {\n  for await (y of z);\n}",
            "x = 1 + await 0;",
        ] {
            let source: Vec<u16> = text.encode_utf16().collect();
            let module = crate::parse_module(&source, crate::ParseOptions { max_nesting: 100 })
                .unwrap_or_else(|errors| panic!("{text:?}: {errors:?}"));
            assert!(module.top_level_await, "{text:?}");
        }
        for (text, construct, line, column) in [
            ("x;\n  import(\"a\");", "dynamic import", 2, 3),
            (
                "import * as ns from \"m\";\nx = 1 + import(\"a\");",
                "dynamic import",
                2,
                9,
            ),
            ("await import(\"a\");", "dynamic import", 1, 7),
        ] {
            let source: Vec<u16> = text.encode_utf16().collect();
            let errors = crate::parse_module(&source, crate::ParseOptions { max_nesting: 100 })
                .err()
                .unwrap_or_else(|| panic!("{text:?} parsed"));
            let found: Vec<(&str, u32, u32)> = errors
                .iter()
                .map(|e| (e.message.as_str(), e.line, e.column))
                .collect();
            let message = std::format!("{construct} is not supported before slice 11");
            assert_eq!(found, vec![(message.as_str(), line, column)], "{text:?}");
        }
    }
}

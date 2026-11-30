#![no_std]
#![forbid(unsafe_code)]
//! `swell-syntax`: the lexer, parser, early errors and scope analysis of swell (design,
//! decision 2).
//!
//! Slice 1 takes the ES5 grammar with strict mode (`docs/design/engine.md`, section 12): `var`
//! and function declarations, every ES5 statement but `with`, every ES5 expression form, the
//! directive prologue and the strict early errors. Slice 2 adds the language core around them:
//! automatic semicolon insertion, labelled statements, `??`, optional chains, the logical
//! assignments, optional catch bindings, trailing commas in calls and parameter lists, numeric
//! separators, a hashbang comment, `\u` escapes in ASCII identifiers, plain methods and
//! shorthand properties in object literals, the `with` statement in non-strict code, the
//! references to `arguments` that need an arguments object ([`Scope::arguments_object`]), and
//! the code compiled at run time: [`parse_eval`] for `eval` and [`parse_dynamic_function`] for
//! the `Function` constructor, beside [`parse_script`], with the direct `eval` calls scope
//! analysis marks ([`Scope::contains_direct_eval`]). Every construct of a later slice is refused
//! with a `SyntaxError` that names the slice: `<construct> is not supported before slice <n>`
//! ("A part before its slice"), which [`message_kind`] tells from a grammar or early error and
//! from the nesting limit by the message alone. An identifier with a code point outside ASCII,
//! written or escaped, was such a refusal until slice 5 brought the tables of `ID_Start` and
//! `ID_Continue`, by which the lexer reads it now (`sec-names-and-keywords`, an omission of
//! `conformance/test262/sections.txt` until slice 5 closes). A regular expression literal is
//! lexed to its end,
//! its pattern is checked at parse by ParsePattern of `swell-regexp` (an error of the pattern is
//! an early error, [`regexp`]), and it is kept as a node of its body and flags, which the engine
//! makes a RegExp of at each evaluation (`sec-literals-regular-expression-literals`).
//!
//! Slice 11 adds the Module goal beside Script: [`parse_module`] parses a [`Module`], strict
//! from its start, with its import and export declarations (`ast::ModuleItem`), the lists
//! ParseModule makes of them (`#sec-parsemodule`) and the early errors of a module. In a Script
//! an import or export declaration is the grammar's `SyntaxError`; `import()` is still refused
//! in both goals, and `import.meta` parses in a module and is the `SyntaxError` "import.meta
//! outside a module" anywhere else.
//!
//! The parser's depth is bounded by [`ParseOptions::max_nesting`], the host's `parser_nesting`
//! (`docs/design/host-interface.md`), and the Rust stack a parse takes by
//! [`ParseOptions::stack_bytes`], through each of the three entries: they share one parser and
//! its one depth counter, and each parse of [`parse_dynamic_function`] stays within the bound on
//! its own. The parser is the only recursion: the walks after it (early
//! errors, scope analysis) keep their work on the heap, and the tree is arenas whose nodes name
//! their children by index, so dropping it does not recurse.
//!
//! Modules: [`error`], `token` and `lexer` (clause 12), [`ast`], `parser` (clauses 13 to 16),
//! `early` (the early errors) with [`regexp`] (the budget of the pattern of a literal), `scope`
//! (directives, strictness, declared and referenced names)
//! and [`ledger`], the one trait every growth of the frontend is charged through before it is
//! made (`docs/design/engine.md`, decision 4, "Memory budget"). Each entry has a charged form
//! ([`parse_script_with`], [`parse_module_with`], [`parse_eval_with`],
//! [`parse_dynamic_function_with`]) that takes a
//! [`Ledger`]; the entries without one are the charged forms with [`Unlimited`]. A charged
//! entry polls the ledger at least once per [`ledger::POLL_INTERVAL`] code units the lexer
//! advances and per as many nodes the early errors and the scope analysis visit, and keeps the
//! ledger in the parser's state, never in a recursive frame. The tree it answers holds what it
//! was charged ([`Script::charged`]); its owner credits that when it drops the tree. An entry
//! that answers errors or a stop has credited everything it charged.

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod ast;
mod early;
pub mod error;
pub mod ledger;
mod lexer;
mod parser;
pub mod regexp;
mod scope;
mod token;

pub use ast::Scope;
pub use error::{MessageKind, SyntaxError, message_kind};
pub use ledger::{Ledger, Stop, Unlimited};
pub use parser::HOLDS;

use alloc::vec;
use alloc::vec::Vec;
use ast::{Ast, StmtId};
use ledger::{HeapBytes, Meter};

/// The options of a parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseOptions {
    /// The host's `parser_nesting`: how deep the parser may recurse and how deep a node of the
    /// tree may be. Passing it is the `SyntaxError` `nesting deeper than parser_nesting
    /// (<limit>)`; at 0 every non-empty source fails.
    pub max_nesting: u32,
}

/// The Rust stack, in bytes, one level of [`ParseOptions::max_nesting`] may take: the bound the
/// frames of every recursion of the parser hold, in an unoptimised build and an optimised one.
/// Measured on x86_64 with rustc 1.99.1 as the smallest stack that holds the deepest source at
/// limits 2,000 and 10,000: at most 181.3 bytes per level in the dev profile without debug
/// information, 213.3 with it (profile `stack-debug`; both nested arrow functions) and 149.3 in
/// the release profile (nested `for`). `tests/sources.rs` holds every kind of nesting to it
/// (`every_nesting_kind_fits_the_stack_bound`).
pub const STACK_BYTES_PER_LEVEL: usize = 224;

/// The Rust stack, in bytes, a parse takes besides its levels, the thread's own start included.
/// Measured as above: about 16 KiB.
pub const STACK_BYTES_FIXED: usize = 32 * 1024;

impl ParseOptions {
    /// The Rust stack, in bytes, a thread must have for [`parse_script`], [`parse_eval`] or
    /// [`parse_dynamic_function`] with these options to end without a stack overflow, whatever
    /// the source: [`STACK_BYTES_FIXED`] plus
    /// `max_nesting` times [`STACK_BYTES_PER_LEVEL`]. The parser's part of the host's
    /// `Limits::min_stack_bytes()` (`docs/design/host-interface.md`, decision 2).
    pub const fn stack_bytes(&self) -> usize {
        STACK_BYTES_FIXED
            .saturating_add((self.max_nesting as usize).saturating_mul(STACK_BYTES_PER_LEVEL))
    }
}

/// A parsed `Script` (`#sec-scripts`) with its analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// The statements of the `ScriptBody`.
    pub body: Vec<StmtId>,
    /// Whether the script is strict mode code: its directive prologue holds a Use Strict
    /// Directive (`#sec-strict-mode-code`).
    pub strict: bool,
    /// The script's var declared names, function declarations to instantiate and references.
    pub scope: Scope,
    pub ast: Ast,
    /// The bytes the ledger of a charged entry holds for this tree: its arenas, node vectors,
    /// names and scopes by capacity. The owner of the tree credits them when it drops it; 0 from
    /// an entry without a ledger.
    pub charged: usize,
}

impl Script {
    /// The bytes the tree owns on the heap, by capacity, summed by a walk of its arenas, their
    /// nodes' vectors and strings, and the scopes: what a charged entry's ledger holds for it.
    pub fn capacity_bytes(&self) -> usize {
        self.body
            .heap_bytes()
            .saturating_add(self.scope.heap_bytes())
            .saturating_add(self.ast.heap_bytes())
    }
}

/// Why a charged entry answered no tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Every `SyntaxError` the parse found, at least one.
    Errors(Vec<SyntaxError>),
    /// The ledger refused a charge or its poll read the interrupt; no error was made.
    Stopped(Stop),
}

impl Failure {
    /// The errors of an entry without a ledger, which never stops but for a refusal of the
    /// allocator: that one is answered as a `SyntaxError` too.
    fn into_errors(self) -> Vec<SyntaxError> {
        match self {
            Failure::Errors(errors) => errors,
            Failure::Stopped(_) => vec![SyntaxError::new("out of memory while parsing", 1, 1)],
        }
    }
}

/// Parses `source`, UTF-16 code units (a UTF-8 source is converted by the caller), as a
/// `Script`: the tree, or every `SyntaxError` the parse found, at least one. A grammar error or a
/// refusal stops the parse and is the only error; the early errors of a source that parses are
/// all reported, in source order. Generator functions and methods, and `async` functions and
/// arrow functions, and async generators with `yield*` in them, parse. So does a class, with its
/// heritage and its early errors. A construct the parse holds back ([`HOLDS`], each with the
/// slice that delivers it) is refused at its first token only once the whole source parsed with
/// no early error, as the one error.
pub fn parse_script(source: &[u16], options: ParseOptions) -> Result<Script, Vec<SyntaxError>> {
    parse_script_with(source, options, &mut Unlimited).map_err(Failure::into_errors)
}

/// [`parse_script`] charged to `ledger` (the module's documentation).
pub fn parse_script_with(
    source: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    let meter = Meter::new(ledger);
    let parsed = parser::parse(source, options.max_nesting, &meter);
    analysed(parsed, options.max_nesting, &[], &meter)
}

/// A parsed `Module` (`#sec-modules`) with the lists ParseModule makes of it
/// (`#sec-parsemodule`) and its analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// The ModuleItems, in source order.
    pub items: Vec<ast::ModuleItem>,
    /// The statements of the module, in source order: each StatementListItem, and the statement
    /// each export declaration holds ([`ast::ExportDeclaration::statement`]). Scope analysis and
    /// a compile step read these.
    pub body: Vec<StmtId>,
    /// [[RequestedModules]], ModuleRequests (`#sec-static-semantics-modulerequests`): each
    /// ModuleRequest Record once by ModuleRequestsEqual, in source order of its first request.
    pub requests: Vec<ast::ModuleRequest>,
    /// [[ImportEntries]] (`#sec-static-semantics-importentries`), in source order.
    pub import_entries: Vec<ast::ImportEntry>,
    /// [[LocalExportEntries]]: the export entries with no [[ModuleRequest]], in source order.
    pub local_export_entries: Vec<ast::ExportEntry>,
    /// [[IndirectExportEntries]]: the re-exports of a name of another module, `export { a }`
    /// of an imported binding rewritten to name what the import names (`#sec-parsemodule`,
    /// step 10.a.ii), and `export * as ns from`, in source order.
    pub indirect_export_entries: Vec<ast::ExportEntry>,
    /// [[StarExportEntries]]: `export * from`, in source order.
    pub star_export_entries: Vec<ast::ExportEntry>,
    /// [[HasTLA]]: the body Contains `await` at its top level, outside every function.
    pub top_level_await: bool,
    /// The module's var declared names, function declarations and references, as scope
    /// analysis gives them for a script of [`Module::body`].
    pub scope: Scope,
    pub ast: Ast,
    /// The bytes the ledger of a charged entry holds for this module, as [`Script::charged`].
    pub charged: usize,
}

impl Module {
    /// The bytes the module owns on the heap, by capacity, as [`Script::capacity_bytes`]: its
    /// tree, items, lists and scope.
    pub fn capacity_bytes(&self) -> usize {
        [
            self.items.heap_bytes(),
            self.body.heap_bytes(),
            self.requests.heap_bytes(),
            self.import_entries.heap_bytes(),
            self.local_export_entries.heap_bytes(),
            self.indirect_export_entries.heap_bytes(),
            self.star_export_entries.heap_bytes(),
            self.scope.heap_bytes(),
            self.ast.heap_bytes(),
        ]
        .iter()
        .fold(0, |sum, bytes| sum.saturating_add(*bytes))
    }
}

/// Parses `source`, UTF-16 code units, as a `Module` (`#sec-modules`): strict mode code from
/// its start, with import and export declarations at its top level, `await` reserved, and no
/// HTML-like comments. The answer is the tree with the lists of ParseModule
/// (`#sec-parsemodule`), or every `SyntaxError` the parse found, at least one, as
/// [`parse_script`] answers them: a grammar error or a refusal is the only error, the early
/// errors of the module (those of every statement in strict mode code, and those of
/// `#sec-module-semantics-static-semantics-early-errors`, `#sec-imports-static-semantics-early-errors`
/// and `#sec-exports-static-semantics-early-errors`) are all reported in source order, and a
/// construct the parse holds (a line of [`HOLDS`]: the `using` and `await using` declarations
/// of slice 15 until their run stories lift them) is refused at its first token once the
/// module parsed with no early error. `import()` (`Expr::ImportCall`) and `import.meta`
/// (`Expr::ImportMeta`) parse, and a top-level `await` sets [`Module::top_level_await`].
pub fn parse_module(source: &[u16], options: ParseOptions) -> Result<Module, Vec<SyntaxError>> {
    parse_module_with(source, options, &mut Unlimited).map_err(Failure::into_errors)
}

/// [`parse_module`] charged to `ledger` (the crate's documentation).
pub fn parse_module_with(
    source: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Module, Failure> {
    let meter = Meter::new(ledger);
    let answer = match parser::parse_module(source, options.max_nesting, &meter) {
        Ok(parsed) => analyse_parsed_module(parsed, options.max_nesting, &meter),
        Err(error) => Err(Failure::Errors(vec![error])),
    };
    let answer = match (answer, meter.stopped()) {
        (_, Some(stop)) => Err(Failure::Stopped(stop)),
        (answer, None) => answer,
    };
    match answer {
        Ok(mut module) => {
            module.charged = meter.held();
            Ok(module)
        }
        Err(failure) => {
            meter.credit_all();
            Err(failure)
        }
    }
}

fn analyse_parsed_module(
    parsed: parser::ParsedModule,
    max_nesting: u32,
    meter: &Meter<'_>,
) -> Result<Module, Failure> {
    let mut ast = parsed.ast;
    let errors = early::check_module(&ast, &parsed.items, &parsed.body, max_nesting, meter);
    if !errors.is_empty() {
        return Err(Failure::Errors(errors));
    }
    // A refusal held back to the end of the parse is the one error of a source with no early
    // error ("A part before its slice").
    if let Some(refusal) = parsed.held {
        return Err(Failure::Errors(vec![refusal]));
    }
    let entries = parser::module_entries(&ast, &parsed.items, meter);
    let scope = scope::analyse(&mut ast, &parsed.body, meter);
    Ok(Module {
        items: parsed.items,
        body: parsed.body,
        requests: entries.requests,
        import_entries: entries.imports,
        local_export_entries: entries.local,
        indirect_export_entries: entries.indirect,
        star_export_entries: entries.star,
        top_level_await: parsed.top_level_await,
        scope,
        ast,
        charged: 0,
    })
}

/// The context of eval code that PerformEval reads before it parses (`#sec-performeval`,
/// steps 7 to 11): the strictness of the caller, the four flags of a direct `eval` whose
/// GetThisEnvironment is a Function Environment Record, and the private names of the classes
/// around a direct `eval`. An indirect `eval`, and a direct one outside function code, has
/// every flag false; an indirect one has no private name. `EvalContext::from(strict_caller)` is
/// the context of a caller of that strictness with every flag false and no private name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EvalContext<'a> {
    /// strictCaller: IsStrict of the direct call; false for an indirect `eval`.
    pub strict_caller: bool,
    /// inFunc: the `eval` is direct and its GetThisEnvironment is a function's.
    pub in_function: bool,
    /// inMethod: that environment HasSuperBinding (the function has a [[HomeObject]]).
    pub in_method: bool,
    /// inDerivedCtor: that function's [[ConstructorKind]] is derived.
    pub in_derived_constructor: bool,
    /// inClassFieldInitializer: that function has a [[ClassFieldInitializerName]].
    pub in_class_field_initializer: bool,
    /// privateIdentifiers (`#sec-evaldeclarationinstantiation`, steps 4 to 6): the
    /// descriptions (`#x`) of the Private Names of the privateEnv PerformEval passes (the
    /// caller's running PrivateEnvironment) and its outer ones, each once, for a direct `eval`;
    /// empty for an indirect one. AllPrivateIdentifiersValid of the eval code (step 7 there)
    /// takes them as the names declared around it.
    pub private_names: &'a [&'a str],
}

impl From<bool> for EvalContext<'_> {
    /// The context of a caller whose strictness is `strict_caller`, with every flag false and
    /// no private name.
    fn from(strict_caller: bool) -> Self {
        EvalContext {
            strict_caller,
            ..EvalContext::default()
        }
    }
}

/// Parses `source` as the eval code of PerformEval (`#sec-performeval`, step 12):
/// `ParseText(x, Script)` in the eval context `context`, strict when the caller is
/// ([`EvalContext::strict_caller`]) or when the source's directive prologue holds a Use Strict
/// Directive, with the early errors of a script of that strictness. The answer is a [`Script`]
/// as [`parse_script`] gives it: its tree, [`Script::strict`] (strictEval), and in
/// [`Script::scope`] the VarDeclaredNames and the function declarations to hoist that
/// EvalDeclarationInstantiation takes (`#sec-evaldeclarationinstantiation`). An empty source is
/// a script with no statement. A `bool` is the context of a caller of that strictness with every
/// flag false.
///
/// The checks of step 12 that read the flags: `new.target` in the body is a SyntaxError unless
/// [`EvalContext::in_function`] is set, which the parser reads at the top of the eval code
/// (`story:new-target-meta-property`). A SuperProperty is a SyntaxError unless
/// [`EvalContext::in_method`] is set, and a SuperCall unless
/// [`EvalContext::in_derived_constructor`] is set: the parse starts with those flags as the
/// code of such a method or constructor starts (an arrow function in the eval code keeps them,
/// any other function sets its own), so where they are not set `super` answers the early errors
/// a script answers (`story:derived-classes-and-super-call`). When
/// [`EvalContext::in_class_field_initializer`] is set, ContainsArguments of the body
/// (`#sec-static-semantics-containsarguments`: an IdentifierReference `arguments` outside every
/// function that is not an arrow function; a class's computed keys, field initializers and
/// static blocks are looked into, its methods are not) is a SyntaxError at the first such
/// `arguments`, the one error of the parse (`story:eval-in-class-field-initializers`).
///
/// AllPrivateIdentifiersValid (`#sec-static-semantics-allprivateidentifiersvalid`, with
/// privateIdentifiers, in `#sec-evaldeclarationinstantiation`, steps 4 to 7): each `a.#x`,
/// `a?.#x` and `#x in a` of the body names a private name of [`EvalContext::private_names`] or
/// of a class of the eval code around it, or it is a SyntaxError; an indirect `eval` passes none
/// (`story:private-names-in-eval-code`). The draft checks it after the var-conflict checks of
/// step 3 there; both are a SyntaxError before any of the eval code runs, and the var checks
/// run only for non-strict eval code, so this parse checks it first.
pub fn parse_eval<'a>(
    source: &[u16],
    context: impl Into<EvalContext<'a>>,
    options: ParseOptions,
) -> Result<Script, Vec<SyntaxError>> {
    parse_eval_with(source, context, options, &mut Unlimited).map_err(Failure::into_errors)
}

/// [`parse_eval`] charged to `ledger` (the module's documentation). The ContainsArguments error
/// of [`EvalContext::in_class_field_initializer`] is answered before a refusal the parser held in
/// the eval code, as the parser's rule on holds orders every error before a held refusal
/// (the field `held` of the parser, set by the construct of a line of `HOLDS`: a `using`
/// declaration is one until its run story; `import.meta` in eval code is the SyntaxError
/// "import.meta outside a module"), so such eval code counts no refusal.
pub fn parse_eval_with<'a>(
    source: &[u16],
    context: impl Into<EvalContext<'a>>,
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    let context = context.into();
    let meter = Meter::new(ledger);
    let parsed = parser::parse_eval(source, options.max_nesting, context, &meter);
    // PerformEval, step 12.h (`#sec-performeval`): with inClassFieldInitializer,
    // ContainsArguments of the body is a SyntaxError.
    let parsed = match parsed {
        Ok(parsed) if context.in_class_field_initializer => {
            match early::contains_arguments(&parsed.ast, &parsed.body, &meter) {
                Some(error) => Err(error),
                None => Ok(parsed),
            }
        }
        parsed => parsed,
    };
    analysed(parsed, options.max_nesting, context.private_names, &meter)
}

/// Parses the parts of CreateDynamicFunction (`#sec-createdynamicfunction`) for kind `normal`
/// (the `Function` constructor): `parameters`, the parameter text P (the parameter arguments
/// joined with ","), alone as `FormalParameters[~Yield, ~Await]`; `body`, the body text, with a
/// line feed before and after, alone as `FunctionBody[~Yield, ~Await]`; then the whole source
/// text `function anonymous(<P>\n) {\n<body>\n}` as a `FunctionExpression` with its early
/// errors: so a parameter text that closes the list early (`a) {`), or a comment that spans the
/// two texts, is a SyntaxError although the whole text would parse, and a body with a Use
/// Strict Directive makes duplicate parameters an error
/// (`#sec-function-definitions-static-semantics-early-errors`). Each parse has the nesting limit
/// of `options` and the parser's one depth counter.
///
/// The answer is a [`Script`] of one expression statement whose expression is the function
/// expression, `FunctionId(0)`, the only function at the top of the tree; its own name is taken
/// off, since the name "anonymous" is given by SetFunctionName (step 35) and not bound inside
/// the function. The kind `generator` has its entry, [`parse_dynamic_generator_function`], the
/// kind `async` its own, [`parse_dynamic_async_function`], and the kind `async-generator` its
/// own, [`parse_dynamic_async_generator_function`].
pub fn parse_dynamic_function(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
) -> Result<Script, Vec<SyntaxError>> {
    parse_dynamic_function_with(parameters, body, options, &mut Unlimited)
        .map_err(Failure::into_errors)
}

/// [`parse_dynamic_function`] charged to `ledger` (the module's documentation).
pub fn parse_dynamic_function_with(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    dynamic_function(
        parser::DynamicKind::Normal,
        parameters,
        body,
        options,
        ledger,
    )
}

/// Parses the parts of CreateDynamicFunction (`#sec-createdynamicfunction`) for kind
/// `generator` (`%GeneratorFunction%`, `#sec-generatorfunction`) as [`parse_dynamic_function`]
/// parses those of kind `normal`, with the grammar symbols of that kind (steps 3 and 18 to 20):
/// `parameters` alone as `FormalParameters[+Yield, ~Await]`; `body`, with a line feed before and
/// after, alone as `GeneratorBody` (`FunctionBody[+Yield, ~Await]`); then the whole source text
/// `function* anonymous(<P>\n) {\n<body>\n}` as a `GeneratorExpression` with its early errors
/// (`#sec-generator-function-definitions-static-semantics-early-errors`): so a YieldExpression
/// in the parameters, and `yield` as a name, are a SyntaxError. The answer is a [`Script`] of
/// one expression statement whose expression is the generator expression, `FunctionId(0)`,
/// its own name taken off. A refusal the parse holds back to its end (an async generator in the
/// body) is answered as [`parse_script`] answers it.
pub fn parse_dynamic_generator_function(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
) -> Result<Script, Vec<SyntaxError>> {
    parse_dynamic_generator_function_with(parameters, body, options, &mut Unlimited)
        .map_err(Failure::into_errors)
}

/// [`parse_dynamic_generator_function`] charged to `ledger` (the module's documentation).
pub fn parse_dynamic_generator_function_with(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    dynamic_function(
        parser::DynamicKind::Generator,
        parameters,
        body,
        options,
        ledger,
    )
}

/// Parses the parts of CreateDynamicFunction (`#sec-createdynamicfunction`) for kind `async`
/// (`%AsyncFunction%`, `#sec-async-function-constructor-arguments`) as
/// [`parse_dynamic_function`] parses those of kind `normal`, with the grammar symbols of that
/// kind (steps 4 and 18 to 20): `parameters` alone as `FormalParameters[~Yield, +Await]`;
/// `body`, with a line feed before and after, alone as `AsyncFunctionBody`
/// (`FunctionBody[~Yield, +Await]`); then the whole source text
/// `async function anonymous(<P>\n) {\n<body>\n}` as an `AsyncFunctionExpression` with its
/// early errors (`#sec-async-function-definitions-static-semantics-early-errors`): so an
/// AwaitExpression in the parameters, and `await` as a name, are a SyntaxError, and `await` in
/// the body is an AwaitExpression. The answer is a [`Script`] of one expression statement whose
/// expression is the `async` function expression, `FunctionId(0)`, its own name taken off. A
/// refusal the parse holds back to its end is answered as [`parse_script`] answers it.
pub fn parse_dynamic_async_function(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
) -> Result<Script, Vec<SyntaxError>> {
    parse_dynamic_async_function_with(parameters, body, options, &mut Unlimited)
        .map_err(Failure::into_errors)
}

/// [`parse_dynamic_async_function`] charged to `ledger` (the module's documentation).
pub fn parse_dynamic_async_function_with(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    dynamic_function(
        parser::DynamicKind::Async,
        parameters,
        body,
        options,
        ledger,
    )
}

/// Parses the parts of CreateDynamicFunction (`#sec-createdynamicfunction`) for kind
/// `async-generator` (`%AsyncGeneratorFunction%`, `#sec-asyncgeneratorfunction`) as
/// [`parse_dynamic_function`] parses those of kind `normal`, with the grammar symbols of that
/// kind (steps 5 and 18 to 20): `parameters` alone as `FormalParameters[+Yield, +Await]`;
/// `body`, with a line feed before and after, alone as `AsyncGeneratorBody`
/// (`FunctionBody[+Yield, +Await]`); then the whole source text
/// `async function* anonymous(<P>\n) {\n<body>\n}` as an `AsyncGeneratorExpression` with its
/// early errors (`#sec-async-generator-function-definitions-static-semantics-early-errors`): so
/// a YieldExpression or an AwaitExpression in the parameters, and `yield` or `await` as a name,
/// are a SyntaxError, and `yield` and `await` in the body are a YieldExpression and an
/// AwaitExpression. The answer is a [`Script`] of one expression statement whose expression is
/// the async generator expression, `FunctionId(0)`, its own name taken off. A refusal the parse
/// holds back to its end (`yield*` in the body) is answered as [`parse_script`] answers it.
pub fn parse_dynamic_async_generator_function(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
) -> Result<Script, Vec<SyntaxError>> {
    parse_dynamic_async_generator_function_with(parameters, body, options, &mut Unlimited)
        .map_err(Failure::into_errors)
}

/// [`parse_dynamic_async_generator_function`] charged to `ledger` (the module's documentation).
pub fn parse_dynamic_async_generator_function_with(
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    dynamic_function(
        parser::DynamicKind::AsyncGenerator,
        parameters,
        body,
        options,
        ledger,
    )
}

/// The three parses of CreateDynamicFunction of `kind`, then the early errors and the scope
/// analysis of the last.
fn dynamic_function(
    kind: parser::DynamicKind,
    parameters: &[u16],
    body: &[u16],
    options: ParseOptions,
    ledger: &mut dyn Ledger,
) -> Result<Script, Failure> {
    let meter = Meter::new(ledger);
    let parsed =
        parser::parse_dynamic_function(kind, parameters, body, options.max_nesting, &meter);
    analysed(parsed, options.max_nesting, &[], &meter)
}

/// The early errors and the scope analysis of what a parse produced, `private_names` the
/// private names declared around the code (eval code's privateIdentifiers; none for a script
/// and `Function` code). A stop of the meter wins over every other answer; on errors or a stop
/// everything the meter holds is credited.
fn analysed(
    parsed: Result<parser::Parsed, SyntaxError>,
    max_nesting: u32,
    private_names: &[&str],
    meter: &Meter<'_>,
) -> Result<Script, Failure> {
    let answer = match parsed {
        Ok(parsed) => analyse_parsed(parsed, max_nesting, private_names, meter),
        Err(error) => Err(Failure::Errors(vec![error])),
    };
    let answer = match (answer, meter.stopped()) {
        (_, Some(stop)) => Err(Failure::Stopped(stop)),
        (answer, None) => answer,
    };
    match answer {
        Ok(mut script) => {
            script.charged = meter.held();
            Ok(script)
        }
        Err(failure) => {
            meter.credit_all();
            Err(failure)
        }
    }
}

fn analyse_parsed(
    parsed: parser::Parsed,
    max_nesting: u32,
    private_names: &[&str],
    meter: &Meter<'_>,
) -> Result<Script, Failure> {
    let mut ast = parsed.ast;
    let (errors, annex_b) = early::check(
        &ast,
        &parsed.body,
        parsed.strict,
        max_nesting,
        private_names,
        meter,
    );
    if !errors.is_empty() {
        return Err(Failure::Errors(errors));
    }
    // A refusal held back to the end of the parse is the one error of a source with no early
    // error ("A part before its slice").
    if let Some(refusal) = parsed.held {
        return Err(Failure::Errors(vec![refusal]));
    }
    let mut scope = scope::analyse(&mut ast, &parsed.body, meter);
    attach_annex_b(&mut ast, &mut scope, annex_b, meter);
    Ok(Script {
        body: parsed.body,
        strict: parsed.strict,
        scope,
        ast,
        charged: 0,
    })
}

/// Moves the Annex B.3.2 candidates `found` ([`early::check`]) into the `annex_b` list of the
/// scope each stands in: that of the script or eval code, `scope`, or that of the function
/// around it. Each list is charged as it grows; what `found` held is credited once it is
/// empty (the names go with their entries, which the scopes hold from now on).
fn attach_annex_b(
    ast: &mut Ast,
    scope: &mut Scope,
    mut found: Vec<early::AnnexBCandidate>,
    m: &Meter<'_>,
) {
    for (owner, entry) in found.drain(..) {
        let list = match owner {
            None => &mut scope.annex_b,
            Some(id) => match ast.functions.get_mut(id.0 as usize) {
                Some(f) => &mut f.scope.annex_b,
                None => continue,
            },
        };
        if m.push(list, entry).is_err() {
            break;
        }
    }
    m.credit(
        found
            .capacity()
            .saturating_mul(size_of::<early::AnnexBCandidate>()),
    );
}

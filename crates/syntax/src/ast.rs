//! The syntax tree of a script: the productions of clauses 13 (`#sec-ecmascript-language-expressions`),
//! 14 (`#sec-ecmascript-language-statements-and-declarations`), 15.2 (`#sec-function-definitions`)
//! and 15.4 (`#sec-method-definitions`: accessors and plain methods) that slices 1, 2 and 6 parse.
//!
//! The tree lives in three arenas, one per kind of node, and a node names its children by index.
//! So dropping a tree is no recursion at all, and a walk over it recurses once per level, a depth
//! the parser bounds by `parser_nesting` (every node records its `depth`, the length of the
//! longest path from it to a leaf, and the parser refuses a node deeper than the limit).
//! Every node records its source position.
//!
//! A module (16.2, `#sec-modules`, slice 11) is a list of [`ModuleItem`]s beside the arenas: an
//! ImportDeclaration or ExportDeclaration is a value of its own, not a node, and every statement
//! a module holds, the declaration of an `export` included, is a node of the statement arena.
//! The records ParseModule computes from the items (`#sec-parsemodule`: [`ModuleRequest`],
//! [`ImportEntry`], [`ExportEntry`]) are kept with them in `crate::Module`.

use crate::ledger::HeapBytes;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// The source position of a node or token: code unit offsets `start..end`, and the `line` and
/// `column` of `start`, both counted from 1 (a column counts UTF-16 code units).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExprId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StmtId(pub u32);

/// A function of the script, numbered in the order its first token appears; an arrow function
/// at its `=>`, after the functions in the initializers of its parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FunctionId(pub u32);

/// The production of `NumericLiteral` a literal matched (`#sec-literals-numeric-literals`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberForm {
    /// `DecimalLiteral` whose integer part, if any, is not a `NonOctalDecimalIntegerLiteral`.
    Decimal,
    /// A `DecimalLiteral` whose integer part is a `NonOctalDecimalIntegerLiteral`: `08`, `09.5`.
    NonOctalDecimal,
    Binary,
    Octal,
    Hex,
    /// `LegacyOctalIntegerLiteral`: `017`.
    LegacyOctal,
}

/// A numeric literal. Its text is kept; its value is the compiler's to compute
/// (`#sec-numericvalue`), with `swell-num`.
#[derive(Clone, Debug, PartialEq)]
pub struct NumberLiteral {
    /// The source text, separators included; the suffix `n` of a BigInt literal is left off.
    pub text: String,
    pub form: NumberForm,
    /// A BigInt literal (`NumericLiteral :: DecimalBigIntegerLiteral` and
    /// `NonDecimalIntegerLiteral BigIntLiteralSuffix`): an integer of the Decimal, Binary, Octal
    /// or Hex form followed by `n`.
    pub bigint: bool,
}

/// A string literal: its `SV` (`#sec-string-literals-static-semantics-sv`) as UTF-16 code units,
/// lone surrogates included, and whether it holds an escape strict mode code forbids
/// (`#sec-string-literals-early-errors`).
#[derive(Clone, Debug, PartialEq)]
pub struct StringLiteral {
    pub value: Vec<u16>,
    /// A `LegacyOctalEscapeSequence`: `\1`, `\07`, `\08`.
    pub legacy_octal_escape: bool,
    /// A `NonOctalDecimalEscapeSequence`: `\8`, `\9`.
    pub non_octal_decimal_escape: bool,
}

/// A regular expression literal (`#sec-literals-regular-expression-literals`): its `BodyText`
/// and `FlagText`. Its pattern is checked at parse (`early.rs`); each evaluation makes a new
/// RegExp of the two (`#sec-regular-expression-literals-runtime-semantics-evaluation`).
#[derive(Clone, Debug, PartialEq)]
pub struct RegExpLiteral {
    pub body: Vec<u16>,
    pub flags: Vec<u16>,
}

/// A `BindingIdentifier` with its position.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Delete,
    Void,
    Typeof,
    Plus,
    Minus,
    BitNot,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateOp {
    Increment,
    Decrement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Mul,
    Div,
    Rem,
    /// `**` (`#sec-exp-operator`), the one right-associative binary operator.
    Exp,
    Add,
    Sub,
    Shl,
    Shr,
    UShr,
    Lt,
    Gt,
    LtEq,
    GtEq,
    Instanceof,
    In,
    Eq,
    NotEq,
    StrictEq,
    StrictNotEq,
    BitAnd,
    BitXor,
    BitOr,
}

/// `&&`, `||` (`#sec-binary-logical-operators`) and `??`, a `CoalesceExpression`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
    Coalesce,
}

/// `=`, a compound assignment or a logical assignment (`&&=`, `||=`, `??=`) of
/// `#sec-assignment-operators`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    Compound(BinaryOp),
    Logical(LogicalOp),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PropertyKey {
    /// An `IdentifierName`, reserved words included.
    Identifier(String),
    String(StringLiteral),
    Number(NumberLiteral),
    /// A ComputedPropertyName `[ AssignmentExpression ]` (`#sec-object-initializer`): the
    /// expression, evaluated and converted by ToPropertyKey (`#sec-topropertykey`) where the
    /// property is defined or read.
    Computed(ExprId),
}

/// The property of a [`Expr::SuperMember`] (`#sec-super-keyword`): `super . IdentifierName` or
/// `super [ Expression ]`, whose value is converted by ToPropertyKey where the reference is read
/// or written.
#[derive(Clone, Debug, PartialEq)]
pub enum SuperKey {
    /// An `IdentifierName`, reserved words included.
    Name(String),
    /// The `Expression` of `super [ Expression ]`.
    Computed(ExprId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PropertyValue {
    /// `PropertyName : AssignmentExpression`.
    Init(ExprId),
    Get(FunctionId),
    Set(FunctionId),
    /// A plain `MethodDefinition`, `name(params) { body }` (`#sec-method-definitions`).
    Method(FunctionId),
    /// `PropertyDefinition : IdentifierReference`, the identifier expression of its value.
    Shorthand(ExprId),
    /// `PropertyDefinition : CoverInitializedName`, `name = init`: the identifier expression
    /// and the initializer. It stands only in an object literal that is read again as an
    /// ObjectAssignmentPattern or an ObjectBindingPattern; one left in an object literal is the
    /// early error of `#sec-object-initializer-static-semantics-early-errors`.
    CoverInitialized(ExprId, ExprId),
    /// `PropertyDefinition : ... AssignmentExpression`, copied by CopyDataProperties
    /// (`#sec-copydataproperties`). Its key is an empty `Identifier` that nothing reads. Its
    /// span ends after the `,` that follows it, when one does: read again as the rest property
    /// of a pattern, which no comma may follow (`#sec-destructuring-assignment`,
    /// `#sec-destructuring-binding-patterns`), that tells it from the last property.
    Spread(ExprId),
}

/// A `PropertyDefinition` of an object literal (`#sec-object-initializer`).
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub key: PropertyKey,
    pub value: PropertyValue,
    pub span: Span,
}

/// How the targets of an object pattern are bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternKind {
    /// An ObjectAssignmentPattern (`#sec-destructuring-assignment`): each target is a reference,
    /// evaluated before its value is read, then PutValue.
    Assignment,
    /// The ObjectBindingPattern of a `var` declaration or a for-in head with `var`:
    /// BindingInitialization with no environment, ResolveBinding before the value is read, then
    /// PutValue (`#sec-runtime-semantics-keyedbindinginitialization`).
    Var,
    /// The ObjectBindingPattern of a `let` or `const` declaration, a parameter or a `catch`
    /// parameter: InitializeReferencedBinding of each name.
    Initialize,
}

/// The target of one property of an object pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternTarget {
    /// A `BindingIdentifier` of a binding pattern.
    Binding(Name),
    /// An assignment target (an identifier, a property access, in parentheses or not) of an
    /// assignment pattern, or a nested object pattern of the same kind.
    Expr(ExprId),
}

/// A `BindingProperty` (`#sec-destructuring-binding-patterns`) or an `AssignmentProperty`
/// (`#sec-destructuring-assignment`): the key read, its target and its default.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternProperty {
    pub key: PropertyKey,
    pub target: PatternTarget,
    /// The `Initializer`, evaluated when the property's value is `undefined`.
    pub default: Option<ExprId>,
    pub span: Span,
}

/// A `BindingElement` or an `AssignmentElement` of an array pattern
/// (`#sec-destructuring-binding-patterns`, `#sec-destructuring-assignment`), or its rest element
/// (`BindingRestElement`, `AssignmentRestElement`), which has no default: its target and its
/// default.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternElement {
    pub target: PatternTarget,
    /// The `Initializer`, evaluated when the element's value is `undefined`.
    pub default: Option<ExprId>,
    pub span: Span,
}

/// A name a binding pattern binds: the name, and the pattern node and property index (of an
/// object pattern) or element index (of an array pattern, elisions counted) of its
/// `BindingIdentifier`.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundName {
    pub name: Name,
    pub pattern: ExprId,
    pub property: u32,
}

/// An ObjectBindingPattern where a binding stands: the pattern node, its BoundNames in source
/// order (`#sec-static-semantics-boundnames`) and whether it holds a default
/// (ContainsExpression, `#sec-static-semantics-containsexpression`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub pattern: ExprId,
    pub names: Vec<BoundName>,
    pub expressions: bool,
    pub span: Span,
}

/// What a declarator, a for-in head, a `catch` clause or a parameter binds: a
/// `BindingIdentifier` or a `BindingPattern`.
#[derive(Clone, Debug, PartialEq)]
pub enum BindingTarget {
    Identifier(Name),
    Pattern(Pattern),
}

impl BindingTarget {
    /// The BoundNames, in source order.
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        let (one, many) = match self {
            BindingTarget::Identifier(name) => (Some(name), &[][..]),
            BindingTarget::Pattern(p) => (None, p.names.as_slice()),
        };
        one.into_iter().chain(many.iter().map(|b| &b.name))
    }

    /// The `BindingIdentifier`, when it is one.
    pub fn identifier(&self) -> Option<&Name> {
        match self {
            BindingTarget::Identifier(name) => Some(name),
            BindingTarget::Pattern(_) => None,
        }
    }

    /// The pattern node, when it is a pattern.
    pub fn pattern(&self) -> Option<ExprId> {
        match self {
            BindingTarget::Identifier(_) => None,
            BindingTarget::Pattern(p) => Some(p.pattern),
        }
    }

    pub fn span(&self) -> Span {
        match self {
            BindingTarget::Identifier(name) => name.span,
            BindingTarget::Pattern(p) => p.span,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    This,
    /// `new.target`, the MetaProperty NewTarget (`#sec-meta-properties`): only where a function
    /// that is not an arrow function encloses it, or in eval code whose context admits it.
    NewTarget,
    /// An `IdentifierReference`.
    Identifier(String),
    Null,
    Boolean(bool),
    Number(NumberLiteral),
    String(StringLiteral),
    RegExp(RegExpLiteral),
    /// An array literal; `None` is an elision.
    Array(Vec<Option<ExprId>>),
    Object(Vec<Property>),
    Function(FunctionId),
    /// A ClassExpression (`#sec-class-definitions`), its [`Class`] record boxed, so that an
    /// expression node keeps its size.
    Class(Box<Class>),
    Unary {
        op: UnaryOp,
        operand: ExprId,
    },
    Update {
        op: UpdateOp,
        prefix: bool,
        operand: ExprId,
    },
    Binary {
        op: BinaryOp,
        left: ExprId,
        right: ExprId,
    },
    Logical {
        op: LogicalOp,
        left: ExprId,
        right: ExprId,
    },
    Conditional {
        test: ExprId,
        consequent: ExprId,
        alternate: ExprId,
    },
    Assign {
        op: AssignOp,
        target: ExprId,
        value: ExprId,
    },
    /// The comma operator, two or more expressions.
    Sequence(Vec<ExprId>),
    /// `object.property`.
    Member {
        object: ExprId,
        property: String,
    },
    /// `object[index]`.
    Index {
        object: ExprId,
        index: ExprId,
    },
    Call {
        callee: ExprId,
        arguments: Vec<ExprId>,
    },
    /// A SuperProperty (`#sec-super-keyword`): `super.name` or `super[expression]`. It stands
    /// only where the nearest function that is not an arrow function is a MethodDefinition.
    SuperMember(SuperKey),
    /// A SuperCall (`#sec-super-keyword`), `super(arguments)`, its arguments as a call's.
    SuperCall(Vec<ExprId>),
    /// `new callee(arguments)`; `None` when the `Arguments` are absent (`new X`).
    New {
        callee: ExprId,
        arguments: Option<Vec<ExprId>>,
    },
    /// An `OptionalExpression` (`#sec-optional-chains`): the expression whose links from its
    /// first `?.` on are skipped, giving `undefined`, when the value before a `?.` is
    /// `undefined` or `null`. Its links are the `Optional...` nodes and ordinary member
    /// accesses and calls.
    OptionalChain(ExprId),
    /// `object?.property`.
    OptionalMember {
        object: ExprId,
        property: String,
    },
    /// `object?.[index]`.
    OptionalIndex {
        object: ExprId,
        index: ExprId,
    },
    /// `callee?.(arguments)`.
    OptionalCall {
        callee: ExprId,
        arguments: Vec<ExprId>,
    },
    /// `object.#name` (`#sec-left-hand-side-expressions`, MemberExpression : MemberExpression .
    /// PrivateIdentifier), or with `optional` the link `object?.#name` of an optional chain
    /// (OptionalChain : ?. PrivateIdentifier). The name's StringValue keeps its `#`.
    PrivateMember {
        object: ExprId,
        name: Name,
        optional: bool,
    },
    /// `#name in right` (`#sec-relational-operators`, RelationalExpression : PrivateIdentifier
    /// in ShiftExpression).
    PrivateIn {
        name: Name,
        right: ExprId,
    },
    /// A `TemplateLiteral` without a tag (`#sec-template-literals`): its template strings in
    /// source order, one more than its substitutions, each `Expression` of a `${ }`.
    Template {
        strings: Vec<TemplateString>,
        substitutions: Vec<ExprId>,
    },
    /// An ObjectBindingPattern or an ObjectAssignmentPattern (`#sec-destructuring-binding-patterns`,
    /// `#sec-destructuring-assignment`), its properties in source order. It destructures the
    /// value its context gives it; an assignment whose target is one has that value as its own.
    /// With `rest`, the last of `properties` is the BindingRestProperty or AssignmentRestProperty
    /// `... target`, whose key is an empty `Identifier` that nothing reads and which has no
    /// default.
    ObjectPattern {
        properties: Vec<PatternProperty>,
        kind: PatternKind,
        rest: bool,
    },
    /// An ArrayBindingPattern or an ArrayAssignmentPattern, its elements in source order, `None`
    /// an elision. It destructures the value its context gives it through the value's iterator,
    /// as an object pattern does by keys. With `rest`, the last of `elements` is the
    /// BindingRestElement or AssignmentRestElement `... target`.
    ArrayPattern {
        elements: Vec<Option<PatternElement>>,
        kind: PatternKind,
        rest: bool,
    },
    /// `... AssignmentExpression`: a SpreadElement of an array literal
    /// (`#sec-array-initializer`) or an argument of a call or `new` (`#sec-argument-lists`),
    /// where alone it stands. Its span ends after the `,` that follows it, when one does: read
    /// again as the rest element of an array pattern, which no comma may follow, that tells it
    /// from the last element. The parenthesized rest element of an arrow's parameters that is
    /// a pattern, `(...[a]) =>`, is one too, its span starting at the `...`.
    Spread(ExprId),
    /// A tagged template, `MemberExpression TemplateLiteral` or `CallExpression TemplateLiteral`
    /// (`#sec-tagged-templates`): the tag, the template strings in source order, one more than
    /// the substitutions, and the substitutions.
    TaggedTemplate {
        tag: ExprId,
        strings: Vec<TaggedString>,
        substitutions: Vec<ExprId>,
    },
    /// A YieldExpression (`#sec-generator-function-definitions`) in the parameters or the body
    /// of a generator: `yield` with its operand or none, and with `delegate` `yield *` with its
    /// operand, which it always has.
    Yield {
        argument: Option<ExprId>,
        delegate: bool,
    },
    /// An AwaitExpression (`#sec-async-function-definitions`), `await UnaryExpression`, where
    /// the grammar's [Await] is set: in the parameters or the body of an `async` function or
    /// arrow function.
    Await(ExprId),
    /// An ImportCall (`#sec-import-calls`), `import ( AssignmentExpression ,opt )` or `import (
    /// AssignmentExpression , AssignmentExpression ,opt )`: the specifier and, with a second
    /// argument, the options. A CallExpression, no MemberExpression (`new import(x)` is no
    /// expression), and no valid assignment target. Held as `dynamic import` until
    /// `story:dynamic-import`.
    ImportCall {
        specifier: ExprId,
        options: Option<ExprId>,
    },
    /// `import.meta`, the MetaProperty ImportMeta (`#sec-meta-properties`): in the Module goal
    /// only (`#sec-left-hand-side-expressions-static-semantics-early-errors`), and no valid
    /// assignment target. Held as `import.meta` until `story:import-meta`.
    ImportMeta,
}

/// One template string of a `TemplateLiteral` (`#sec-templatestring`), as UTF-16 code units:
/// its TV (`#sec-static-semantics-tv`), the value a template without a tag concatenates, and its
/// TRV (`#sec-static-semantics-trv`), the source text between its delimiters with each CR LF
/// and CR made a LF. A string with a NotEscapeSequence, whose TV is undefined, is an early error
/// of a template without a tag (`#sec-static-semantics-template-early-errors`) and never in a
/// tree.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateString {
    pub cooked: Vec<u16>,
    pub raw: Vec<u16>,
}

/// One template string of a tagged template, as UTF-16 code units: its TV, `None` when it holds
/// a NotEscapeSequence (the TV is then undefined, `#sec-static-semantics-tv`; the early error of
/// `#sec-static-semantics-template-early-errors` reads a template without a tag only), and its
/// TRV (`#sec-static-semantics-trv`).
#[derive(Clone, Debug, PartialEq)]
pub struct TaggedString {
    pub cooked: Option<Vec<u16>>,
    pub raw: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExprNode {
    pub expr: Expr,
    pub span: Span,
    /// The longest path from this node to a leaf, counted in nodes, through functions.
    pub depth: u32,
    /// Whether the expression stood in a `ParenthesizedExpression`.
    pub parenthesized: bool,
}

/// A `VariableDeclaration` or a `LexicalBinding`.
#[derive(Clone, Debug, PartialEq)]
pub struct VarDeclarator {
    pub target: BindingTarget,
    pub init: Option<ExprId>,
}

/// The keyword of a declaration: a `VariableStatement` (`#sec-variable-statement`) or a
/// `LexicalDeclaration` (`#sec-let-and-const-declarations`), and the same in the head of a `for`
/// or a `for`-`in`; with `using` and `await using`, the UsingDeclaration and the
/// AwaitUsingDeclaration of `#sec-let-and-const-declarations`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclKind {
    Var,
    Let,
    Const,
    /// `using BindingList ;`: a lexical, immutable binding whose value is disposed when the
    /// scope ends.
    Using,
    /// `await using BindingList ;`, written where `await` is a keyword: as `Using`, disposed
    /// with an await.
    AwaitUsing,
}

impl DeclKind {
    /// Whether the declaration is a `let`, `const`, `using` or `await using` one.
    pub fn is_lexical(self) -> bool {
        self != DeclKind::Var
    }

    /// Whether the declaration is a `const`, `using` or `await using` one: IsConstantDeclaration
    /// (`#sec-static-semantics-isconstantdeclaration`), whose bindings are immutable and need an
    /// Initializer outside the head of a for-in or a for-of.
    pub fn is_constant(self) -> bool {
        matches!(
            self,
            DeclKind::Const | DeclKind::Using | DeclKind::AwaitUsing
        )
    }

    /// Whether the declaration is a `using` or an `await using` one.
    pub fn is_using(self) -> bool {
        matches!(self, DeclKind::Using | DeclKind::AwaitUsing)
    }

    /// The keywords of a `using` declaration as the early errors name them: `using` or
    /// `await using`; `let`, `const` and `var` for the others.
    pub fn keywords(self) -> &'static str {
        match self {
            DeclKind::Var => "var",
            DeclKind::Let => "let",
            DeclKind::Const => "const",
            DeclKind::Using => "using",
            DeclKind::AwaitUsing => "await using",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ForInit {
    Var(DeclKind, Vec<VarDeclarator>),
    Expression(ExprId),
}

/// The left side of `for (... in ...)`.
#[derive(Clone, Debug, PartialEq)]
pub enum ForInTarget {
    Var(DeclKind, BindingTarget),
    /// `var BindingIdentifier Initializer` of a for-in head in non-strict code
    /// (`#sec-initializers-in-forin-statement-heads`): the name, which is never a pattern, and
    /// the initializer, evaluated and assigned once before the head's expression.
    VarInit(BindingTarget, ExprId),
    /// A `LeftHandSideExpression`: an assignment target or an ObjectAssignmentPattern.
    Expression(ExprId),
}

/// The iterationKind of ForIn/OfHeadEvaluation (`#sec-runtime-semantics-forinofheadevaluation`)
/// of a [`Stmt::ForIn`]: the keys of a for-in, the values of a for-of, the awaited values of a
/// for-await-of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IterationKind {
    /// `for (... in ...)`: EnumerateObjectProperties.
    Enumerate,
    /// `for (... of ...)`: GetIterator with kind sync.
    Iterate,
    /// `for await (... of ...)`, where [Await] is set: GetIterator with kind async, and each
    /// result of `next` awaited (async-iterate).
    AsyncIterate,
}

/// A name a `let` or `const` declaration binds (the BoundNames of a `LexicalDeclaration`), or a
/// function declaration in a block or a `case` block ([`Ast::lexical_names`]), with the
/// statement that declares it.
#[derive(Clone, Debug, PartialEq)]
pub struct LexicalName {
    pub name: Name,
    /// Whether the declaration is `const` (IsConstantDeclaration).
    pub constant: bool,
    pub declaration: StmtId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCase {
    /// `None` for `default`.
    pub test: Option<ExprId>,
    pub body: Vec<StmtId>,
    pub span: Span,
}

/// A `Catch`; `param` is `None` for `catch Block`, which binds nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    pub param: Option<BindingTarget>,
    pub body: Vec<StmtId>,
}

/// The parts of a [`Stmt::For`].
#[derive(Clone, Debug, PartialEq)]
pub struct ForStmt {
    pub init: Option<ForInit>,
    pub test: Option<ExprId>,
    pub update: Option<ExprId>,
    pub body: StmtId,
}

/// The parts of a [`Stmt::ForIn`].
#[derive(Clone, Debug, PartialEq)]
pub struct ForInStmt {
    pub target: ForInTarget,
    pub object: ExprId,
    pub body: StmtId,
    pub iteration: IterationKind,
}

/// The parts of a [`Stmt::Try`].
#[derive(Clone, Debug, PartialEq)]
pub struct TryStmt {
    pub block: Vec<StmtId>,
    pub handler: Option<CatchClause>,
    pub finalizer: Option<Vec<StmtId>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Block(Vec<StmtId>),
    /// A `VariableStatement` or a `LexicalDeclaration`.
    Var(DeclKind, Vec<VarDeclarator>),
    Empty,
    Expression(ExprId),
    If {
        test: ExprId,
        consequent: StmtId,
        alternate: Option<StmtId>,
    },
    DoWhile {
        body: StmtId,
        test: ExprId,
    },
    While {
        test: ExprId,
        body: StmtId,
    },
    /// A `for ( ; ; )` statement, its record boxed so that the node of a `Block` or an `Empty`
    /// stays small (`docs/design/engine.md`, decision 4).
    For(Box<ForStmt>),
    /// `for (target in object) body` or `for (target of object) body`: one statement with its
    /// `iteration` kind, whose head declares, binds and assigns alike
    /// (`#sec-for-in-and-for-of-statements`); its record boxed like a `for`'s.
    ForIn(Box<ForInStmt>),
    /// `continue` with its `LabelIdentifier`, if any, boxed like the label of a `Labelled`.
    Continue(Option<Box<Name>>),
    /// `break` with its `LabelIdentifier`, if any, boxed like the label of a `Labelled`.
    Break(Option<Box<Name>>),
    Return(Option<ExprId>),
    Switch {
        discriminant: ExprId,
        cases: Vec<SwitchCase>,
    },
    Throw(ExprId),
    /// A `try` statement, its record boxed like a `for`'s.
    Try(Box<TryStmt>),
    Debugger,
    FunctionDeclaration(FunctionId),
    /// A ClassDeclaration (`#sec-class-definitions`), its [`Class`] record boxed. It binds its
    /// name as a `let` declaration does: a LexicallyDeclaredName of the statement list it stands
    /// in, at the top of a body too (`#sec-block-static-semantics-lexicallydeclarednames`,
    /// `#sec-scripts-static-semantics-lexicallydeclarednames`).
    Class(Box<Class>),
    /// `LabelIdentifier : LabelledItem` (`#sec-labelled-statements`); the item is a statement.
    Labelled {
        label: Box<Name>,
        body: StmtId,
    },
    /// `with ( Expression ) Statement` (`#sec-with-statement`), in non-strict code only.
    With {
        object: ExprId,
        body: StmtId,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StmtNode {
    pub stmt: Stmt,
    pub span: Span,
    /// The longest path from this node to a leaf, counted in nodes, through functions.
    pub depth: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionKind {
    Declaration,
    Expression,
    Getter,
    Setter,
    /// A plain method of an object literal (`#sec-method-definitions`): no own name binding,
    /// no [[Construct]].
    Method,
    /// An `ArrowFunction` (`#sec-arrow-function-definitions`): no name, no [[Construct]], no
    /// `this` and no `arguments` of its own ([[ThisMode]] lexical). Its parameters are the
    /// `ArrowParameters`, a `BindingIdentifier` or the `CoverParenthesizedExpressionAndArrowParameterList`
    /// read again as `ArrowFormalParameters`. A `ConciseBody` that is an `ExpressionBody` is
    /// held as a body of one `return` statement of that expression, whose span is the
    /// expression's: the value of the call is the expression's value
    /// (`#sec-arrow-function-definitions-runtime-semantics-evaluatebody`). Its span runs from
    /// the first token of its parameters to the end of its body.
    Arrow,
    /// The constructor of a class (`#sec-class-definitions`, ConstructorMethod): the written
    /// `constructor` method, or the default one the parser makes when the class has none, with
    /// no parameter and an empty body. Numbered at the class's `{`; its span is the class's,
    /// since F's [[SourceText]] is the source text of the class (`docs/design/engine.md`,
    /// section 3, "Classes", item 1).
    ClassConstructor,
    /// The initializers of one run of fields of a class, read as one body, the function's own
    /// code (item 1 and item 4 of "Classes"); numbered at the first token of its first field.
    FieldInitializer,
    /// A ClassStaticBlock (`#sec-class-definitions`).
    StaticBlock,
}

/// A ClassDeclaration or a ClassExpression (`#sec-class-definitions`), the record of
/// `docs/design/engine.md`, section 3, "Classes", item 1. All of it is strict mode code
/// (`#sec-strict-mode-code`).
#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    /// The BindingIdentifier; a declaration has one, but the declaration of `export default`
    /// (`ClassDeclaration[+Default]`, `#sec-exports`) may not.
    pub name: Option<Name>,
    /// The LeftHandSideExpression of the ClassHeritage, `extends` and it.
    pub heritage: Option<ExprId>,
    /// The constructor, a function of kind [`FunctionKind::ClassConstructor`]: the written one
    /// or the default one.
    pub constructor: FunctionId,
    /// Whether `constructor` is the default one the parser made (ClassDefinitionEvaluation,
    /// step 14: ConstructorMethod of the ClassBody is empty): of a class with a heritage it
    /// passes its arguments to the parent as they are, which a written one cannot say.
    pub default_constructor: bool,
    /// The ClassElements but the constructor and the empty ones (`;`), in source order.
    pub elements: Vec<ClassElement>,
    /// The initializer of the instance elements (`docs/design/engine.md`, section 3, "Classes",
    /// item 4), a function of kind [`FunctionKind::FieldInitializer`] whose body holds the
    /// initializers of the fields that are not static, each an expression statement, in source
    /// order; present when the class has a field or a private method that is not static, and
    /// numbered at the first token of the first such element.
    pub instance_elements: Option<FunctionId>,
    /// From `class` to the `}` of the body.
    pub span: Span,
}

/// The name of a class element, a `ClassElementName`.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassKey {
    /// A literal PropertyName: an IdentifierName, a string or a number, never
    /// [`PropertyKey::Computed`].
    Literal(PropertyKey),
    /// A ComputedPropertyName, `[ AssignmentExpression ]`, evaluated and converted by
    /// ToPropertyKey as the class is defined.
    Computed(ExprId),
    /// A PrivateIdentifier, `#` and its name (`#sec-private-names`).
    Private(Name),
}

/// A ClassElement other than the constructor and `;` (`#sec-class-definitions`), with its span
/// from its first token (`static` included) to its last.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassElement {
    /// A MethodDefinition: its name and its function, whose kind is `kind`,
    /// [`FunctionKind::Method`] (a generator, `async` or async generator method by the
    /// function's flags), [`FunctionKind::Getter`] or [`FunctionKind::Setter`].
    Method {
        is_static: bool,
        key: ClassKey,
        kind: FunctionKind,
        function: FunctionId,
        span: Span,
    },
    /// A FieldDefinition: its name and its Initializer, if any, which is code of `function`,
    /// the function of kind [`FunctionKind::FieldInitializer`] of its run of fields: for a
    /// static field the run of consecutive static fields it belongs to, numbered at the first
    /// token of the run's first field; for any other field [`Class::instance_elements`]. The
    /// function's body holds the initializer as an expression statement.
    Field {
        is_static: bool,
        key: ClassKey,
        initializer: Option<ExprId>,
        function: FunctionId,
        span: Span,
    },
    /// A ClassStaticBlock, its function of kind [`FunctionKind::StaticBlock`].
    StaticBlock { function: FunctionId, span: Span },
}

impl Class {
    /// Calls `f` on each child of the class: the heritage, the constructor, then each
    /// element's computed name and function, in the order of their numbers. A field's
    /// initializer is code of its run's function, which is visited once, after the computed
    /// name of the run's first field; the instance elements' function is visited at the first
    /// element that is not static and is a field or a private method, before its function.
    pub(crate) fn children(&self, f: &mut dyn FnMut(Child)) {
        if let Some(e) = self.heritage {
            f(Child::Expr(e));
        }
        f(Child::Function(self.constructor));
        let mut instance = self.instance_elements;
        let mut run = None;
        for element in &self.elements {
            match element {
                ClassElement::Method {
                    is_static,
                    key,
                    function,
                    ..
                } => {
                    if let ClassKey::Computed(e) = key {
                        f(Child::Expr(*e));
                    }
                    if !is_static
                        && matches!(key, ClassKey::Private(_))
                        && let Some(id) = instance.take()
                    {
                        f(Child::Function(id));
                    }
                    f(Child::Function(*function));
                }
                ClassElement::Field {
                    is_static,
                    key,
                    function,
                    ..
                } => {
                    if let ClassKey::Computed(e) = key {
                        f(Child::Expr(*e));
                    }
                    let first = if *is_static {
                        run != Some(*function)
                    } else {
                        instance.take().is_some()
                    };
                    if first {
                        f(Child::Function(*function));
                    }
                }
                ClassElement::StaticBlock { function, .. } => f(Child::Function(*function)),
            }
            run = match element {
                ClassElement::Field {
                    is_static: true,
                    function,
                    ..
                } => Some(*function),
                _ => None,
            };
        }
    }
}

/// A ModuleExportName (`#sec-modules`): an IdentifierName, reserved words included, or a
/// StringLiteral, whose SV must be well-formed UTF-16
/// (`#sec-module-semantics-static-semantics-early-errors`,
/// `#sec-static-semantics-isstringwellformedunicode`).
#[derive(Clone, Debug, PartialEq)]
pub enum ModuleExportName {
    Identifier(Name),
    /// The SV of the StringLiteral and its position.
    String {
        value: Vec<u16>,
        span: Span,
    },
}

impl ModuleExportName {
    pub fn span(&self) -> Span {
        match self {
            ModuleExportName::Identifier(name) => name.span,
            ModuleExportName::String { span, .. } => *span,
        }
    }
}

/// One entry `AttributeKey : StringLiteral` of a WithClause (`#sec-imports`): the PropName of
/// its key (an IdentifierName or the SV of a StringLiteral), the SV of its value, and the
/// position of its key.
#[derive(Clone, Debug, PartialEq)]
pub struct WithEntry {
    pub key: Vec<u16>,
    pub value: Vec<u16>,
    pub span: Span,
}

/// The `from ModuleSpecifier` of a declaration, or the ModuleSpecifier of `import "m"`, with
/// its WithClause: the SV of the specifier, the entries of the clause in source order (none
/// without a clause and for `with {}`), and the position of the specifier.
#[derive(Clone, Debug, PartialEq)]
pub struct FromClause {
    pub specifier: Vec<u16>,
    pub with: Vec<WithEntry>,
    pub span: Span,
}

/// An ImportSpecifier (`#sec-imports`): the name imported and the ImportedBinding. For
/// `import { x }` the name is the IdentifierName of the binding.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportSpecifier {
    pub imported: ModuleExportName,
    pub local: Name,
}

/// An ImportDeclaration (`#sec-imports`): `import ImportClause FromClause WithClause? ;` or
/// `import ModuleSpecifier WithClause? ;`, the second with no binding.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportDeclaration {
    /// The ImportedDefaultBinding.
    pub default: Option<Name>,
    /// The ImportedBinding of a NameSpaceImport, `* as name`.
    pub namespace: Option<Name>,
    /// The ImportSpecifiers of NamedImports, in source order (`{}` has none).
    pub named: Vec<ImportSpecifier>,
    pub from: FromClause,
    /// From `import` to its `;` or the end of its last token.
    pub span: Span,
}

impl ImportDeclaration {
    /// The BoundNames (`#sec-static-semantics-boundnames`), in source order.
    pub fn bound_names(&self) -> impl Iterator<Item = &Name> {
        self.default
            .iter()
            .chain(self.namespace.iter())
            .chain(self.named.iter().map(|s| &s.local))
    }
}

/// An ExportSpecifier (`#sec-exports`): `name` or `name as exported`.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportSpecifier {
    /// The first ModuleExportName: a local binding without a FromClause, a name of the other
    /// module with one.
    pub local: ModuleExportName,
    /// The second ModuleExportName, after `as`; `None` when there is none, and the name is
    /// exported as `local`.
    pub exported: Option<ModuleExportName>,
}

impl ExportSpecifier {
    /// The name the specifier exports: the second ModuleExportName, or the first.
    pub fn exported(&self) -> &ModuleExportName {
        self.exported.as_ref().unwrap_or(&self.local)
    }
}

/// An ExportDeclaration (`#sec-exports`).
#[derive(Clone, Debug, PartialEq)]
pub enum ExportDeclaration {
    /// `export * FromClause WithClause? ;`.
    Star { from: FromClause, span: Span },
    /// `export * as ModuleExportName FromClause WithClause? ;`.
    StarAs {
        name: ModuleExportName,
        from: FromClause,
        span: Span,
    },
    /// `export NamedExports FromClause WithClause? ;`.
    NamedFrom {
        specifiers: Vec<ExportSpecifier>,
        from: FromClause,
        span: Span,
    },
    /// `export NamedExports ;`, each specifier naming a local binding.
    Named {
        specifiers: Vec<ExportSpecifier>,
        span: Span,
    },
    /// `export VariableStatement` or `export Declaration`: the statement of the declaration, a
    /// statement of the module's body.
    Declaration(StmtId),
    /// `export default HoistableDeclaration` or `export default ClassDeclaration`: the
    /// statement of the declaration, whose name may be absent (`[+Default]`; it then binds
    /// `*default*`), and the position of `default`.
    DefaultDeclaration { statement: StmtId, span: Span },
    /// `export default AssignmentExpression ;`: an expression statement of the module's body
    /// holding the expression, whose value is bound to `*default*`, and the position of
    /// `default`.
    DefaultExpression { statement: StmtId, span: Span },
}

impl ExportDeclaration {
    /// The statement of the module's body the declaration holds, if any.
    pub fn statement(&self) -> Option<StmtId> {
        match self {
            ExportDeclaration::Declaration(statement)
            | ExportDeclaration::DefaultDeclaration { statement, .. }
            | ExportDeclaration::DefaultExpression { statement, .. } => Some(*statement),
            ExportDeclaration::Star { .. }
            | ExportDeclaration::StarAs { .. }
            | ExportDeclaration::NamedFrom { .. }
            | ExportDeclaration::Named { .. } => None,
        }
    }

    /// The FromClause of the declaration, if it has one: the declaration has one
    /// ModuleRequest (`#sec-static-semantics-modulerequests`).
    pub fn from(&self) -> Option<&FromClause> {
        match self {
            ExportDeclaration::Star { from, .. }
            | ExportDeclaration::StarAs { from, .. }
            | ExportDeclaration::NamedFrom { from, .. } => Some(from),
            ExportDeclaration::Named { .. }
            | ExportDeclaration::Declaration(_)
            | ExportDeclaration::DefaultDeclaration { .. }
            | ExportDeclaration::DefaultExpression { .. } => None,
        }
    }
}

/// A ModuleItem (`#sec-modules`), in source order.
#[derive(Clone, Debug, PartialEq)]
pub enum ModuleItem {
    Import(ImportDeclaration),
    Export(ExportDeclaration),
    /// A StatementListItem, a statement of the module's body.
    Stmt(StmtId),
}

impl ModuleItem {
    /// The FromClause of an import or export declaration that has one, whose ModuleRequest
    /// the item contributes to ModuleRequests (`#sec-static-semantics-modulerequests`).
    pub fn from(&self) -> Option<&FromClause> {
        match self {
            ModuleItem::Import(declaration) => Some(&declaration.from),
            ModuleItem::Export(declaration) => declaration.from(),
            ModuleItem::Stmt(_) => None,
        }
    }
}

/// An ImportAttribute Record (`#sec-modulerequest-record`): [[Key]] and [[Value]].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImportAttribute {
    pub key: Vec<u16>,
    pub value: Vec<u16>,
}

/// A ModuleRequest Record (`#sec-modulerequest-record`): [[Specifier]] and [[Attributes]],
/// sorted by key as WithClauseToAttributes sorts them (`#sec-withclausetoattributes`), each
/// key once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleRequest {
    pub specifier: Vec<u16>,
    pub attributes: Vec<ImportAttribute>,
}

/// The [[ImportName]] of an ImportEntry Record (`#sec-importentry-record`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportName {
    /// The StringValue of the name.
    Name(String),
    /// namespace: the request is for the module's namespace object.
    Namespace,
}

/// An ImportEntry Record (`#sec-importentry-record`). [[ModuleRequest]] is an index into the
/// module's requests (`Module::requests`), which hold each ModuleRequest Record once
/// (ModuleRequestsEqual).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportEntry {
    pub module_request: usize,
    pub import_name: ImportName,
    pub local_name: String,
}

/// The [[ImportName]] of an ExportEntry Record (`#sec-exportentry-record`) that is not null.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportImportName {
    /// The StringValue of the name.
    Name(String),
    /// namespace: `export * as ns from "mod"`.
    Namespace,
    /// all-but-default: `export * from "mod"`.
    AllButDefault,
}

/// An ExportEntry Record (`#sec-exportentry-record`). [[ModuleRequest]] is an index into the
/// module's requests, as for an [`ImportEntry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub export_name: Option<String>,
    pub module_request: Option<usize>,
    pub import_name: Option<ExportImportName>,
    pub local_name: Option<String>,
}

/// What scope analysis found for a function body or the script (`src/scope.rs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scope {
    /// `VarDeclaredNames` (`#sec-static-semantics-vardeclarednames`), each name once, in source
    /// order of its first declaration; function declarations of the body included.
    pub var_names: Vec<String>,
    /// The function declarations to instantiate, as GlobalDeclarationInstantiation and
    /// FunctionDeclarationInstantiation take them: the last declaration of each name, in source
    /// order.
    pub functions: Vec<FunctionId>,
    /// The names the `let` and `const` declarations at the top level of the body bind, in
    /// source order: the BoundNames of its LexicallyScopedDeclarations
    /// (`#sec-static-semantics-lexicallyscopeddeclarations`; a function declaration at the top
    /// level of a body is var scoped, and one in a block is a lexical name of that block,
    /// [`Ast::lexical_names`]).
    pub lexical: Vec<LexicalName>,
    /// The `IdentifierReference`s of the body itself (not of nested functions), each name once,
    /// in source order of its first reference.
    pub references: Vec<String>,
    /// Whether a function needs an arguments object (`#sec-functiondeclarationinstantiation`,
    /// steps 15 to 18; made only where its code can observe it, `docs/design/engine.md`,
    /// decision 3): its own code references `arguments` or holds a direct `eval` call (decision
    /// 3, "Names", item 4), or an arrow function in it does, at any depth of arrows, where no
    /// arrow between binds the name `arguments` itself ("`this` and `arguments` in an arrow
    /// function", item 2); and no parameter is named `arguments`, nor, when no parameter has an
    /// initializer, a function or a lexical declaration of the body (steps 17 and 18). Always
    /// false for the script and for an arrow function, which never has one (step 16).
    pub arguments_object: bool,
    /// Whether the body's own code (not a nested function's) holds a `with` statement, whose
    /// body's references are looked up by name (decision 3, "Names").
    pub contains_with: bool,
    /// Whether the body's own code (not a nested function's) holds a direct `eval` call: a call
    /// whose callee, its parentheses removed, is the IdentifierReference `eval`
    /// (`#sec-function-calls-runtime-semantics-evaluation`, step 6), not an optional call.
    /// The initializers of a function's parameters are its own code.
    pub contains_direct_eval: bool,
    /// Whether the initializers of a function's parameters hold a direct `eval` call
    /// themselves (not in a nested function): in non-strict code its `var` names go to a
    /// record outside the parameters' (`#sec-functiondeclarationinstantiation`, step 20).
    pub parameters_contain_direct_eval: bool,
    /// The function declarations of the body's own code (not a nested function's) that satisfy
    /// the static half of the test of B.3.2.1, B.3.2.2 and B.3.2.3
    /// (`#sec-block-level-function-declarations-web-legacy-compatibility-semantics`), in source
    /// order, one entry for each declaration (a name declared twice has two): the code is
    /// non-strict, the declaration is a plain `FunctionDeclaration` directly in a Block, a
    /// `case` or `default` clause or a block of a `try`, replacing it by `var F;` would be no
    /// early error, and `F` is no parameter name of the function. The run-time half (`F` is not
    /// `arguments`, no binding of that name exists yet, the global and variable environments of
    /// script and eval code) is the instantiation's.
    pub annex_b: Vec<AnnexBFunction>,
}

/// A function declaration of [`Scope::annex_b`]: a block-level declaration that also gets a
/// `var` binding of the enclosing function, script or eval code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnexBFunction {
    /// The StringValue of its BindingIdentifier, F.
    pub name: String,
    /// The function the declaration makes.
    pub function: FunctionId,
    /// The `FunctionDeclaration` statement, in a Block, a `case` or `default` clause or a block
    /// of a `try`.
    pub statement: StmtId,
}

/// A `FunctionDeclaration`, `FunctionExpression`, an accessor or method of an object literal, or
/// an `ArrowFunction`; a `GeneratorDeclaration` or `GeneratorExpression` is a declaration or an
/// expression with `generator`, an `AsyncFunctionDeclaration`, `AsyncFunctionExpression` or
/// `AsyncArrowFunction` one with `asynchronous`.
#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub kind: FunctionKind,
    pub name: Option<Name>,
    /// Whether the function is a generator (`function*`, `#sec-generator-function-definitions`):
    /// its parameters and body have the [Yield] parameter of the grammar.
    pub generator: bool,
    /// Whether the function is an `async` function or arrow function
    /// (`#sec-async-function-definitions`, `#sec-async-arrow-function-definitions`): its
    /// parameters and body have the [Await] parameter of the grammar, and its span starts at
    /// its `async`.
    pub asynchronous: bool,
    /// The FormalParameters, one per parameter in order, each a `BindingIdentifier` or an
    /// ObjectBindingPattern, the rest parameter last (`#sec-function-definitions`).
    pub params: Vec<BindingTarget>,
    /// The Initializer of each parameter, beside its name in `params`: empty when no parameter
    /// has one, else as long as `params`, `None` for a parameter without one.
    pub initializers: Vec<Option<ExprId>>,
    /// Whether the last of `params` is a FunctionRestParameter.
    pub rest: bool,
    pub body: Vec<StmtId>,
    /// Whether the function's code is strict mode code (`#sec-strict-mode-code`): it is
    /// contained in strict code or its body starts with a Use Strict Directive.
    pub strict: bool,
    pub scope: Scope,
    pub span: Span,
    /// The longest path from this function to a leaf, counted in nodes.
    pub depth: u32,
}

impl Function {
    /// IsSimpleParameterList (`#sec-static-semantics-issimpleparameterlist`): no initializer,
    /// no rest parameter and no pattern.
    pub fn is_simple(&self) -> bool {
        self.initializers.is_empty()
            && !self.rest
            && self.params.iter().all(|p| p.identifier().is_some())
    }

    /// ContainsExpression of the FormalParameters
    /// (`#sec-static-semantics-containsexpression`): a parameter has an initializer, or a
    /// pattern has a default.
    pub fn has_parameter_expressions(&self) -> bool {
        !self.initializers.is_empty()
            || self
                .params
                .iter()
                .any(|p| matches!(p, BindingTarget::Pattern(p) if p.expressions))
    }

    /// The BoundNames of the FormalParameters, in source order.
    pub fn parameter_names(&self) -> impl Iterator<Item = &Name> {
        self.params.iter().flat_map(BindingTarget::names)
    }

    /// The Initializer of parameter `i`, if it has one.
    pub fn initializer(&self, i: usize) -> Option<ExprId> {
        self.initializers.get(i).copied().flatten()
    }

    /// ExpectedArgumentCount (`#sec-static-semantics-expectedargumentcount`): the parameters
    /// before the first one with an initializer or the rest parameter.
    pub fn expected_argument_count(&self) -> usize {
        let plain = if self.rest {
            self.params.len().saturating_sub(1)
        } else {
            self.params.len()
        };
        self.initializers
            .iter()
            .position(Option::is_some)
            .map_or(plain, |first| first.min(plain))
    }
}

/// The arenas of a tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ast {
    pub(crate) exprs: Vec<ExprNode>,
    pub(crate) stmts: Vec<StmtNode>,
    pub(crate) functions: Vec<Function>,
}

/// A child of a node, for walks that go one level at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Child {
    Expr(ExprId),
    Stmt(StmtId),
    Function(FunctionId),
}

impl Ast {
    pub fn expr(&self, id: ExprId) -> Option<&ExprNode> {
        self.exprs.get(id.0 as usize)
    }

    pub fn stmt(&self, id: StmtId) -> Option<&StmtNode> {
        self.stmts.get(id.0 as usize)
    }

    pub fn function(&self, id: FunctionId) -> Option<&Function> {
        self.functions.get(id.0 as usize)
    }

    /// Every function, in source order.
    pub fn functions(&self) -> &[Function] {
        &self.functions
    }

    /// Whether a call (not an optional call) of `callee` is a direct `eval`, as far as the source
    /// tells (`#sec-function-calls-runtime-semantics-evaluation`, step 6): the callee, its
    /// parentheses removed, is the IdentifierReference `eval`. Whether the call then performs
    /// PerformEval depends on the value it calls, `%eval%` of the current realm, and is known
    /// only when it runs.
    pub fn is_direct_eval_callee(&self, callee: ExprId) -> bool {
        matches!(self.expr(callee).map(|n| &n.expr), Some(Expr::Identifier(name)) if name == "eval")
    }

    /// The BoundNames of the declaration statement `s` (`#sec-static-semantics-boundnames`), in
    /// source order: the names of a `var`, `let` or `const` declaration, or the name of a
    /// function or class declaration, none when it has none (`export default function () {}`).
    pub fn declared_names(&self, s: StmtId) -> impl Iterator<Item = &Name> {
        let statement = self.stmt(s).map(|n| &n.stmt);
        let declarators: &[VarDeclarator] = match statement {
            Some(Stmt::Var(_, declarators)) => declarators,
            _ => &[],
        };
        let single = match statement {
            Some(Stmt::FunctionDeclaration(f)) => self.function(*f).and_then(|f| f.name.as_ref()),
            Some(Stmt::Class(class)) => class.name.as_ref(),
            _ => None,
        };
        declarators
            .iter()
            .flat_map(|d| d.target.names())
            .chain(single)
    }

    /// The number of children of the statement `id`: what a walk pushes for it.
    pub fn stmt_child_count(&self, id: StmtId) -> usize {
        let mut count = 0usize;
        if let Some(n) = self.stmt(id) {
            n.stmt.children(|_| count += 1);
        }
        count
    }

    /// The number of children of the expression `id`.
    pub fn expr_child_count(&self, id: ExprId) -> usize {
        let mut count = 0usize;
        if let Some(n) = self.expr(id) {
            n.expr.children(|_| count += 1);
        }
        count
    }

    /// [`Ast::push_children`] onto a stack whose growth is charged to `m` first: the children
    /// are counted, the room for them made, then they are pushed.
    pub(crate) fn push_children_charged<S>(
        &self,
        of: Child,
        stack: &mut Vec<S>,
        step: impl Fn(Child) -> S,
        m: &crate::ledger::Meter<'_>,
    ) -> Result<(), crate::ledger::Stop> {
        let mut count = 0usize;
        match of {
            Child::Expr(id) => {
                if let Some(n) = self.expr(id) {
                    n.expr.children(|_| count += 1);
                }
            }
            Child::Stmt(id) => {
                if let Some(n) = self.stmt(id) {
                    n.stmt.children(|_| count += 1);
                }
            }
            Child::Function(id) => {
                count = self.function(id).map_or(0, |f| {
                    f.initializers
                        .iter()
                        .flatten()
                        .count()
                        .saturating_add(f.params.iter().filter_map(BindingTarget::pattern).count())
                        .saturating_add(f.body.len())
                });
            }
        }
        m.grow_by(stack, count)?;
        self.push_children(of, stack, step);
        Ok(())
    }

    /// Pushes the children of the node `of` onto the work stack of a walk, each made a step by
    /// `step`, so that popping them gives them in source order. A walk that pops one step at a
    /// time keeps its work on the heap: its Rust stack does not grow with the depth of the tree.
    pub(crate) fn push_children<S>(
        &self,
        of: Child,
        stack: &mut Vec<S>,
        step: impl Fn(Child) -> S,
    ) {
        let mark = stack.len();
        match of {
            Child::Expr(id) => {
                if let Some(n) = self.expr(id) {
                    n.expr.children(|c| stack.push(step(c)));
                }
            }
            Child::Stmt(id) => {
                if let Some(n) = self.stmt(id) {
                    n.stmt.children(|c| stack.push(step(c)));
                }
            }
            Child::Function(id) => {
                if let Some(f) = self.function(id) {
                    for (i, p) in f.params.iter().enumerate() {
                        if let Some(e) = p.pattern() {
                            stack.push(step(Child::Expr(e)));
                        }
                        if let Some(e) = f.initializer(i) {
                            stack.push(step(Child::Expr(e)));
                        }
                    }
                    for s in &f.body {
                        stack.push(step(Child::Stmt(*s)));
                    }
                }
            }
        }
        if let Some(pushed) = stack.get_mut(mark..) {
            pushed.reverse();
        }
    }

    /// The depth of a child, 0 for an index that names nothing.
    pub(crate) fn depth(&self, child: Child) -> u32 {
        match child {
            Child::Expr(id) => self.expr(id).map_or(0, |n| n.depth),
            Child::Stmt(id) => self.stmt(id).map_or(0, |n| n.depth),
            Child::Function(id) => self.function(id).map_or(0, |f| f.depth),
        }
    }
}

// What each part of a tree owns on the heap, by capacity: the walk `Script::capacity_bytes`
// sums, and what a drop of a part credits.

impl HeapBytes for NumberLiteral {
    fn heap_bytes(&self) -> usize {
        self.text.heap_bytes()
    }
}

impl HeapBytes for StringLiteral {
    fn heap_bytes(&self) -> usize {
        self.value.heap_bytes()
    }
}

impl HeapBytes for RegExpLiteral {
    fn heap_bytes(&self) -> usize {
        self.body
            .heap_bytes()
            .saturating_add(self.flags.heap_bytes())
    }
}

impl HeapBytes for TemplateString {
    fn heap_bytes(&self) -> usize {
        self.cooked
            .heap_bytes()
            .saturating_add(self.raw.heap_bytes())
    }
}

impl HeapBytes for TaggedString {
    fn heap_bytes(&self) -> usize {
        self.cooked
            .heap_bytes()
            .saturating_add(self.raw.heap_bytes())
    }
}

impl HeapBytes for Name {
    fn heap_bytes(&self) -> usize {
        self.name.heap_bytes()
    }
}

impl HeapBytes for PropertyKey {
    fn heap_bytes(&self) -> usize {
        match self {
            PropertyKey::Identifier(name) => name.heap_bytes(),
            PropertyKey::String(s) => s.heap_bytes(),
            PropertyKey::Number(n) => n.heap_bytes(),
            PropertyKey::Computed(_) => 0,
        }
    }
}

impl HeapBytes for Property {
    fn heap_bytes(&self) -> usize {
        self.key.heap_bytes()
    }
}

impl HeapBytes for PatternTarget {
    fn heap_bytes(&self) -> usize {
        match self {
            PatternTarget::Binding(name) => name.heap_bytes(),
            PatternTarget::Expr(_) => 0,
        }
    }
}

impl HeapBytes for PatternProperty {
    fn heap_bytes(&self) -> usize {
        self.key
            .heap_bytes()
            .saturating_add(self.target.heap_bytes())
    }
}

impl HeapBytes for PatternElement {
    fn heap_bytes(&self) -> usize {
        self.target.heap_bytes()
    }
}

impl HeapBytes for BoundName {
    fn heap_bytes(&self) -> usize {
        self.name.heap_bytes()
    }
}

impl HeapBytes for BindingTarget {
    fn heap_bytes(&self) -> usize {
        match self {
            BindingTarget::Identifier(name) => name.heap_bytes(),
            BindingTarget::Pattern(p) => p.names.heap_bytes(),
        }
    }
}

impl HeapBytes for Expr {
    fn heap_bytes(&self) -> usize {
        match self {
            Expr::This
            | Expr::NewTarget
            | Expr::ImportCall { .. }
            | Expr::ImportMeta
            | Expr::Null
            | Expr::Boolean(_)
            | Expr::Function(_)
            | Expr::Unary { .. }
            | Expr::Update { .. }
            | Expr::Binary { .. }
            | Expr::Logical { .. }
            | Expr::Conditional { .. }
            | Expr::Assign { .. }
            | Expr::Index { .. }
            | Expr::OptionalChain(_)
            | Expr::OptionalIndex { .. }
            | Expr::Spread(_)
            | Expr::Yield { .. }
            | Expr::Await(_) => 0,
            Expr::Class(class) => size_of::<Class>().saturating_add(class.heap_bytes()),
            Expr::Identifier(name) => name.heap_bytes(),
            Expr::Number(n) => n.heap_bytes(),
            Expr::String(s) => s.heap_bytes(),
            Expr::RegExp(r) => r.heap_bytes(),
            Expr::Array(elements) => elements.heap_bytes(),
            Expr::Object(properties) => properties.heap_bytes(),
            Expr::Sequence(list) => list.heap_bytes(),
            Expr::Member { property, .. } | Expr::OptionalMember { property, .. } => {
                property.heap_bytes()
            }
            Expr::Call { arguments, .. } | Expr::OptionalCall { arguments, .. } => {
                arguments.heap_bytes()
            }
            Expr::SuperMember(SuperKey::Name(name)) => name.heap_bytes(),
            Expr::SuperMember(SuperKey::Computed(_)) => 0,
            Expr::SuperCall(arguments) => arguments.heap_bytes(),
            Expr::PrivateMember { name, .. } | Expr::PrivateIn { name, .. } => name.heap_bytes(),
            Expr::New { arguments, .. } => arguments.heap_bytes(),
            Expr::Template {
                strings,
                substitutions,
            } => strings
                .heap_bytes()
                .saturating_add(substitutions.heap_bytes()),
            Expr::ObjectPattern { properties, .. } => properties.heap_bytes(),
            Expr::ArrayPattern { elements, .. } => elements.heap_bytes(),
            Expr::TaggedTemplate {
                strings,
                substitutions,
                ..
            } => strings
                .heap_bytes()
                .saturating_add(substitutions.heap_bytes()),
        }
    }
}

impl HeapBytes for ExprNode {
    fn heap_bytes(&self) -> usize {
        self.expr.heap_bytes()
    }
}

impl HeapBytes for VarDeclarator {
    fn heap_bytes(&self) -> usize {
        self.target.heap_bytes()
    }
}

impl HeapBytes for ForInit {
    fn heap_bytes(&self) -> usize {
        match self {
            ForInit::Var(_, declarators) => declarators.heap_bytes(),
            ForInit::Expression(_) => 0,
        }
    }
}

impl HeapBytes for ForInTarget {
    fn heap_bytes(&self) -> usize {
        match self {
            ForInTarget::Var(_, target) | ForInTarget::VarInit(target, _) => target.heap_bytes(),
            ForInTarget::Expression(_) => 0,
        }
    }
}

impl HeapBytes for SwitchCase {
    fn heap_bytes(&self) -> usize {
        self.body.heap_bytes()
    }
}

impl HeapBytes for CatchClause {
    fn heap_bytes(&self) -> usize {
        self.param
            .heap_bytes()
            .saturating_add(self.body.heap_bytes())
    }
}

impl HeapBytes for Stmt {
    fn heap_bytes(&self) -> usize {
        match self {
            Stmt::Empty
            | Stmt::Expression(_)
            | Stmt::If { .. }
            | Stmt::DoWhile { .. }
            | Stmt::While { .. }
            | Stmt::Return(_)
            | Stmt::Throw(_)
            | Stmt::Debugger
            | Stmt::FunctionDeclaration(_)
            | Stmt::With { .. } => 0,
            Stmt::Class(class) => size_of::<Class>().saturating_add(class.heap_bytes()),
            Stmt::Block(body) => body.heap_bytes(),
            Stmt::Var(_, declarators) => declarators.heap_bytes(),
            Stmt::For(f) => size_of::<ForStmt>().saturating_add(f.init.heap_bytes()),
            Stmt::ForIn(f) => size_of::<ForInStmt>().saturating_add(f.target.heap_bytes()),
            Stmt::Continue(label) | Stmt::Break(label) => label
                .as_ref()
                .map_or(0, |l| size_of::<Name>().saturating_add(l.heap_bytes())),
            Stmt::Switch { cases, .. } => cases.heap_bytes(),
            Stmt::Try(t) => size_of::<TryStmt>()
                .saturating_add(t.block.heap_bytes())
                .saturating_add(t.handler.heap_bytes())
                .saturating_add(t.finalizer.heap_bytes()),
            Stmt::Labelled { label, .. } => size_of::<Name>().saturating_add(label.heap_bytes()),
        }
    }
}

impl HeapBytes for StmtNode {
    fn heap_bytes(&self) -> usize {
        self.stmt.heap_bytes()
    }
}

impl HeapBytes for LexicalName {
    fn heap_bytes(&self) -> usize {
        self.name.heap_bytes()
    }
}

impl HeapBytes for Scope {
    fn heap_bytes(&self) -> usize {
        self.var_names
            .heap_bytes()
            .saturating_add(self.functions.heap_bytes())
            .saturating_add(self.lexical.heap_bytes())
            .saturating_add(self.references.heap_bytes())
            .saturating_add(self.annex_b.heap_bytes())
    }
}

impl HeapBytes for AnnexBFunction {
    fn heap_bytes(&self) -> usize {
        self.name.heap_bytes()
    }
}

impl HeapBytes for ClassKey {
    fn heap_bytes(&self) -> usize {
        match self {
            ClassKey::Literal(key) => key.heap_bytes(),
            ClassKey::Computed(_) => 0,
            ClassKey::Private(name) => name.heap_bytes(),
        }
    }
}

impl HeapBytes for ClassElement {
    fn heap_bytes(&self) -> usize {
        match self {
            ClassElement::Method { key, .. } | ClassElement::Field { key, .. } => key.heap_bytes(),
            ClassElement::StaticBlock { .. } => 0,
        }
    }
}

impl HeapBytes for Class {
    /// What the record owns beside its own box: its name and its elements.
    fn heap_bytes(&self) -> usize {
        self.name
            .heap_bytes()
            .saturating_add(self.elements.heap_bytes())
    }
}

impl HeapBytes for Function {
    fn heap_bytes(&self) -> usize {
        self.name
            .heap_bytes()
            .saturating_add(self.params.heap_bytes())
            .saturating_add(self.initializers.heap_bytes())
            .saturating_add(self.body.heap_bytes())
            .saturating_add(self.scope.heap_bytes())
    }
}

impl HeapBytes for ModuleExportName {
    fn heap_bytes(&self) -> usize {
        match self {
            ModuleExportName::Identifier(name) => name.heap_bytes(),
            ModuleExportName::String { value, .. } => value.heap_bytes(),
        }
    }
}

impl HeapBytes for WithEntry {
    fn heap_bytes(&self) -> usize {
        self.key
            .heap_bytes()
            .saturating_add(self.value.heap_bytes())
    }
}

impl HeapBytes for FromClause {
    fn heap_bytes(&self) -> usize {
        self.specifier
            .heap_bytes()
            .saturating_add(self.with.heap_bytes())
    }
}

impl HeapBytes for ImportSpecifier {
    fn heap_bytes(&self) -> usize {
        self.imported
            .heap_bytes()
            .saturating_add(self.local.heap_bytes())
    }
}

impl HeapBytes for ImportDeclaration {
    fn heap_bytes(&self) -> usize {
        self.default
            .heap_bytes()
            .saturating_add(self.namespace.heap_bytes())
            .saturating_add(self.named.heap_bytes())
            .saturating_add(self.from.heap_bytes())
    }
}

impl HeapBytes for ExportSpecifier {
    fn heap_bytes(&self) -> usize {
        self.local
            .heap_bytes()
            .saturating_add(self.exported.heap_bytes())
    }
}

impl HeapBytes for ExportDeclaration {
    fn heap_bytes(&self) -> usize {
        match self {
            ExportDeclaration::Star { from, .. } => from.heap_bytes(),
            ExportDeclaration::StarAs { name, from, .. } => {
                name.heap_bytes().saturating_add(from.heap_bytes())
            }
            ExportDeclaration::NamedFrom {
                specifiers, from, ..
            } => specifiers.heap_bytes().saturating_add(from.heap_bytes()),
            ExportDeclaration::Named { specifiers, .. } => specifiers.heap_bytes(),
            ExportDeclaration::Declaration(_)
            | ExportDeclaration::DefaultDeclaration { .. }
            | ExportDeclaration::DefaultExpression { .. } => 0,
        }
    }
}

impl HeapBytes for ModuleItem {
    fn heap_bytes(&self) -> usize {
        match self {
            ModuleItem::Import(declaration) => declaration.heap_bytes(),
            ModuleItem::Export(declaration) => declaration.heap_bytes(),
            ModuleItem::Stmt(_) => 0,
        }
    }
}

impl HeapBytes for ImportAttribute {
    fn heap_bytes(&self) -> usize {
        self.key
            .heap_bytes()
            .saturating_add(self.value.heap_bytes())
    }
}

impl HeapBytes for ModuleRequest {
    fn heap_bytes(&self) -> usize {
        self.specifier
            .heap_bytes()
            .saturating_add(self.attributes.heap_bytes())
    }
}

impl HeapBytes for ImportName {
    fn heap_bytes(&self) -> usize {
        match self {
            ImportName::Name(name) => name.heap_bytes(),
            ImportName::Namespace => 0,
        }
    }
}

impl HeapBytes for ImportEntry {
    fn heap_bytes(&self) -> usize {
        self.import_name
            .heap_bytes()
            .saturating_add(self.local_name.heap_bytes())
    }
}

impl HeapBytes for ExportImportName {
    fn heap_bytes(&self) -> usize {
        match self {
            ExportImportName::Name(name) => name.heap_bytes(),
            ExportImportName::Namespace | ExportImportName::AllButDefault => 0,
        }
    }
}

impl HeapBytes for ExportEntry {
    fn heap_bytes(&self) -> usize {
        self.export_name
            .heap_bytes()
            .saturating_add(self.import_name.heap_bytes())
            .saturating_add(self.local_name.heap_bytes())
    }
}

impl HeapBytes for Ast {
    /// The three arenas by capacity and what their nodes own.
    fn heap_bytes(&self) -> usize {
        self.exprs
            .heap_bytes()
            .saturating_add(self.stmts.heap_bytes())
            .saturating_add(self.functions.heap_bytes())
    }
}

impl Expr {
    /// Calls `f` on each child of the expression, in source order.
    pub(crate) fn children(&self, mut f: impl FnMut(Child)) {
        match self {
            Expr::This
            | Expr::NewTarget
            | Expr::ImportMeta
            | Expr::Identifier(_)
            | Expr::Null
            | Expr::Boolean(_)
            | Expr::Number(_)
            | Expr::String(_)
            | Expr::RegExp(_) => {}
            Expr::ImportCall { specifier, options } => {
                f(Child::Expr(*specifier));
                if let Some(options) = options {
                    f(Child::Expr(*options));
                }
            }
            Expr::Array(elements) => {
                for e in elements.iter().flatten() {
                    f(Child::Expr(*e));
                }
            }
            Expr::Object(properties) => {
                for p in properties {
                    if let PropertyKey::Computed(key) = p.key {
                        f(Child::Expr(key));
                    }
                    match p.value {
                        PropertyValue::Init(e)
                        | PropertyValue::Shorthand(e)
                        | PropertyValue::Spread(e) => f(Child::Expr(e)),
                        PropertyValue::CoverInitialized(name, init) => {
                            f(Child::Expr(name));
                            f(Child::Expr(init));
                        }
                        PropertyValue::Get(id)
                        | PropertyValue::Set(id)
                        | PropertyValue::Method(id) => f(Child::Function(id)),
                    }
                }
            }
            Expr::ObjectPattern { properties, .. } => {
                for p in properties {
                    if let PropertyKey::Computed(key) = p.key {
                        f(Child::Expr(key));
                    }
                    if let PatternTarget::Expr(e) = p.target {
                        f(Child::Expr(e));
                    }
                    if let Some(e) = p.default {
                        f(Child::Expr(e));
                    }
                }
            }
            Expr::ArrayPattern { elements, .. } => {
                for p in elements.iter().flatten() {
                    if let PatternTarget::Expr(e) = p.target {
                        f(Child::Expr(e));
                    }
                    if let Some(e) = p.default {
                        f(Child::Expr(e));
                    }
                }
            }
            Expr::Spread(e) | Expr::Await(e) => f(Child::Expr(*e)),
            Expr::Yield { argument, .. } => {
                if let Some(e) = argument {
                    f(Child::Expr(*e));
                }
            }
            Expr::Function(id) => f(Child::Function(*id)),
            Expr::Class(class) => class.children(&mut f),
            Expr::Unary { operand, .. } | Expr::Update { operand, .. } => f(Child::Expr(*operand)),
            Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
                f(Child::Expr(*left));
                f(Child::Expr(*right));
            }
            Expr::Conditional {
                test,
                consequent,
                alternate,
            } => {
                f(Child::Expr(*test));
                f(Child::Expr(*consequent));
                f(Child::Expr(*alternate));
            }
            Expr::Assign { target, value, .. } => {
                f(Child::Expr(*target));
                f(Child::Expr(*value));
            }
            Expr::Sequence(list) => {
                for e in list {
                    f(Child::Expr(*e));
                }
            }
            Expr::Member { object, .. } | Expr::OptionalMember { object, .. } => {
                f(Child::Expr(*object))
            }
            Expr::OptionalChain(e) => f(Child::Expr(*e)),
            Expr::Index { object, index } | Expr::OptionalIndex { object, index } => {
                f(Child::Expr(*object));
                f(Child::Expr(*index));
            }
            Expr::Call { callee, arguments } | Expr::OptionalCall { callee, arguments } => {
                f(Child::Expr(*callee));
                for e in arguments {
                    f(Child::Expr(*e));
                }
            }
            Expr::SuperMember(SuperKey::Name(_)) => {}
            Expr::SuperMember(SuperKey::Computed(key)) => f(Child::Expr(*key)),
            Expr::SuperCall(arguments) => {
                for e in arguments {
                    f(Child::Expr(*e));
                }
            }
            Expr::PrivateMember { object, .. } => f(Child::Expr(*object)),
            Expr::PrivateIn { right, .. } => f(Child::Expr(*right)),
            Expr::New { callee, arguments } => {
                f(Child::Expr(*callee));
                for e in arguments.iter().flatten() {
                    f(Child::Expr(*e));
                }
            }
            Expr::Template { substitutions, .. } => {
                for e in substitutions {
                    f(Child::Expr(*e));
                }
            }
            Expr::TaggedTemplate {
                tag, substitutions, ..
            } => {
                f(Child::Expr(*tag));
                for e in substitutions {
                    f(Child::Expr(*e));
                }
            }
        }
    }
}

impl Stmt {
    /// Calls `f` on each child of the statement, in source order.
    pub(crate) fn children(&self, mut f: impl FnMut(Child)) {
        let list = |list: &[StmtId], f: &mut dyn FnMut(Child)| {
            for s in list {
                f(Child::Stmt(*s));
            }
        };
        match self {
            Stmt::Block(body) => list(body, &mut f),
            Stmt::Var(_, declarators) => {
                for d in declarators {
                    if let Some(e) = d.target.pattern() {
                        f(Child::Expr(e));
                    }
                    if let Some(e) = d.init {
                        f(Child::Expr(e));
                    }
                }
            }
            Stmt::Empty | Stmt::Continue(_) | Stmt::Break(_) | Stmt::Debugger => {}
            Stmt::Labelled { body, .. } => f(Child::Stmt(*body)),
            Stmt::Expression(e) | Stmt::Throw(e) => f(Child::Expr(*e)),
            Stmt::If {
                test,
                consequent,
                alternate,
            } => {
                f(Child::Expr(*test));
                f(Child::Stmt(*consequent));
                if let Some(s) = alternate {
                    f(Child::Stmt(*s));
                }
            }
            Stmt::DoWhile { body, test } => {
                f(Child::Stmt(*body));
                f(Child::Expr(*test));
            }
            Stmt::While { test, body } => {
                f(Child::Expr(*test));
                f(Child::Stmt(*body));
            }
            Stmt::For(for_stmt) => {
                let ForStmt {
                    init,
                    test,
                    update,
                    body,
                } = &**for_stmt;
                match init {
                    Some(ForInit::Var(_, declarators)) => {
                        for d in declarators {
                            if let Some(e) = d.target.pattern() {
                                f(Child::Expr(e));
                            }
                            if let Some(e) = d.init {
                                f(Child::Expr(e));
                            }
                        }
                    }
                    Some(ForInit::Expression(e)) => f(Child::Expr(*e)),
                    None => {}
                }
                if let Some(e) = test {
                    f(Child::Expr(*e));
                }
                if let Some(e) = update {
                    f(Child::Expr(*e));
                }
                f(Child::Stmt(*body));
            }
            Stmt::ForIn(for_in) => {
                let ForInStmt {
                    target,
                    object,
                    body,
                    ..
                } = &**for_in;
                match target {
                    ForInTarget::Expression(e) => f(Child::Expr(*e)),
                    ForInTarget::Var(_, t) => {
                        if let Some(e) = t.pattern() {
                            f(Child::Expr(e));
                        }
                    }
                    ForInTarget::VarInit(_, init) => f(Child::Expr(*init)),
                }
                f(Child::Expr(*object));
                f(Child::Stmt(*body));
            }
            Stmt::Return(e) => {
                if let Some(e) = e {
                    f(Child::Expr(*e));
                }
            }
            Stmt::Switch {
                discriminant,
                cases,
            } => {
                f(Child::Expr(*discriminant));
                for case in cases {
                    if let Some(e) = case.test {
                        f(Child::Expr(e));
                    }
                    list(&case.body, &mut f);
                }
            }
            Stmt::Try(try_stmt) => {
                let TryStmt {
                    block,
                    handler,
                    finalizer,
                } = &**try_stmt;
                list(block, &mut f);
                if let Some(h) = handler {
                    if let Some(e) = h.param.as_ref().and_then(BindingTarget::pattern) {
                        f(Child::Expr(e));
                    }
                    list(&h.body, &mut f);
                }
                if let Some(body) = finalizer {
                    list(body, &mut f);
                }
            }
            Stmt::FunctionDeclaration(id) => f(Child::Function(*id)),
            Stmt::Class(class) => class.children(&mut f),
            Stmt::With { object, body } => {
                f(Child::Expr(*object));
                f(Child::Stmt(*body));
            }
        }
    }
}

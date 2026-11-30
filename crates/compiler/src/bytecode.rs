//! The bytecode of swell (`docs/design/engine.md`, decision 3): a stack machine whose every
//! ECMAScript frame lives on the engine's own frame stack.
//!
//! # The machine the instructions run on
//!
//! A frame has an instruction index, an operand stack, `locals` slots (each starts as
//! `undefined`; a slot of a `let` or `const` binding is uninitialized from the entry of its
//! scope to its declaration, [`Instruction::Uninitialize`], as are the slots of the records
//! [`Instruction::PushLexicalEnv`] makes), the running execution context's LexicalEnvironment
//! (an Environment Record, `#sec-environment-records`), its handler table and, for a script, a
//! completion value register that starts as `undefined`. The instructions of one template run
//! in that frame; a jump names the index of an instruction of the same template.
//!
//! # Operands
//!
//! Every operand is a `u32`: an index into the constants of the [`Code`] (`strings`, `numbers`,
//! `bigints`, `functions`), a slot, an environment hop count, a count of values or an instruction index.
//! [`crate::CompileError`] is the answer when a template would need more than `u32::MAX`
//! instructions, constants or slots.
//!
//! # Values on the operand stack
//!
//! Besides language values the stack holds five kinds of engine entries, each produced and
//! consumed by instructions of this set only: the reference of a global name
//! ([`Instruction::ResolveGlobal`]), the reference of a name looked up at run time
//! ([`Instruction::ResolveName`]), the enumerator of a for-in statement
//! ([`Instruction::ForInStart`]), the Iterator Record of a for-of statement, an array pattern
//! or a `yield*` ([`Instruction::GetIterator`]) and the tag of a completion record ([`Instruction::Tag`]).
//!
//! # Completion records
//!
//! A `finally` block is entered with a completion record on the operand stack (`#sec-try-statement`):
//! two entries, a value and a tag on top. Tag [`TAG_NORMAL`] is a normal completion (the value is
//! `undefined`), [`TAG_THROW`] a throw completion of the value, [`TAG_RETURN`] a return of the value,
//! and every tag from [`TAG_FIRST_JUMP`] up a `break` or `continue` that leaves the try statement
//! (the value is `undefined`): which one, the code after the `finally` block says
//! ([`Instruction::JumpIfTag`]). The interpreter makes the throw record itself, when an exception
//! reaches a [`HandlerKind::Finally`] handler; the compiled code makes the others.
//!
//! # Step budget
//!
//! The interpreter charges one step per instruction and checks the budget at every
//! [`Instruction::LoopJump`], call and return (decision 3). Every jump whose target is not after
//! it is a `LoopJump`; every other jump goes forward. So a loop cannot run without passing a
//! check.

use alloc::vec::Vec;
use swell_syntax::ast::{FunctionKind, Span};

/// Tag of a normal completion record.
pub const TAG_NORMAL: u32 = 0;
/// Tag of a throw completion record, pushed by the interpreter.
pub const TAG_THROW: u32 = 1;
/// Tag of a return completion record.
pub const TAG_RETURN: u32 = 2;
/// The first tag of a `break` or `continue` completion record.
pub const TAG_FIRST_JUMP: u32 = 3;

/// One instruction. The stack effect is written `[before] -> [after]`, top of the stack last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instruction {
    // ---- values --------------------------------------------------------------------------
    /// `[] -> [undefined]`.
    Undefined,
    /// `[] -> [null]`.
    Null,
    /// `[] -> [true]`.
    True,
    /// `[] -> [false]`.
    False,
    /// `[] -> [n]`: the Number constant `numbers[k]`.
    Number(u32),
    /// `[] -> [n]`: the BigInt constant `bigints[k]`, a new BigInt record of its limbs (the
    /// BigIntValue of a literal, `#sec-static-semantics-bigintvalue`).
    BigInt(u32),
    /// `[] -> [s]`: the String constant `strings[k]`.
    String(u32),
    /// `[] -> [this]`: ResolveThisBinding (`#sec-resolvethisbinding`); a function's `this` is
    /// bound by OrdinaryCallBindThis (`#sec-ordinarycallbindthis`); an arrow function's is the
    /// value its [`Instruction::ArrowClosure`] kept.
    This,
    /// `[] -> [t]`: GetNewTarget (`#sec-getnewtarget`): the NewTarget of the running frame, the
    /// constructor of a [[Construct]] or `undefined` for a call; an arrow function's is the
    /// value its [`Instruction::ArrowClosure`] kept, and eval code's the caller's.
    NewTarget,
    /// `[] -> [f]`: a function object made from `functions[k]` with the LexicalEnvironment as
    /// its environment: InstantiateOrdinaryFunctionObject for a declaration
    /// (`#sec-runtime-semantics-instantiateordinaryfunctionobject`), MakeMethod with
    /// DefineMethodProperty's function for an accessor, and for an expression
    /// InstantiateOrdinaryFunctionExpression
    /// (`#sec-runtime-semantics-instantiateordinaryfunctionexpression`): when the template has
    /// [`FunctionTemplate::self_binding`], its environment is a new declarative environment of one
    /// immutable binding, slot 0, holding the function itself.
    Closure(u32),
    /// `[] -> [f]`: InstantiateArrowFunctionExpression
    /// (`#sec-runtime-semantics-instantiatearrowfunctionexpression`) of the arrow function
    /// `functions[k]`, with the LexicalEnvironment as its environment: [[ThisMode]] lexical, no
    /// [[Construct]], no `prototype`. The function object keeps the `this` value of the frame
    /// that runs this instruction, and a call of it puts that value in its own frame's `this`
    /// in place of OrdinaryCallBindThis (`docs/design/engine.md`, decision 3, "`this` and
    /// `arguments` in an arrow function", item 1); so [`Instruction::This`] in the arrow's code,
    /// in an arrow in it and in eval code in it reads that value.
    ArrowClosure(u32),

    // ---- the operand stack ------------------------------------------------------------------
    /// `[a] -> []`.
    Pop,
    /// `[a] -> [a, a]`.
    Dup,
    /// `[a, b] -> [a, b, a, b]`.
    Dup2,
    /// `[x1 .. xn, a] -> [a, x1 .. xn]`: the top value moves below the `n` values under it.
    Bury(u32),
    /// `[x1 .. xn, a] -> [a]`: the `n` values below the top are dropped.
    Nip(u32),

    // ---- bindings -------------------------------------------------------------------------
    /// `[] -> [v]`: local slot `n`.
    GetLocal(u32),
    /// `[v] -> [v]`: stores into local slot `n`.
    SetLocal(u32),
    /// `[] -> [v]`: slot `slot` of the environment `hops` outward from the LexicalEnvironment.
    GetEnv {
        hops: u32,
        slot: u32,
    },
    /// `[v] -> [v]`: stores into slot `slot` of the environment `hops` outward.
    SetEnv {
        hops: u32,
        slot: u32,
    },
    /// `[v] -> [v]`: SetMutableBinding of the immutable binding named `strings[k]`
    /// (`#sec-declarative-environment-records-setmutablebinding-n-v-s`, step 5): in strict code a
    /// `TypeError`, otherwise nothing.
    AssignImmutable(u32),
    /// `[] -> [v]`: ResolveBinding of `strings[k]` in the global environment and GetValue
    /// (`#sec-resolvebinding`, `#sec-getvalue`): a `ReferenceError` when it is unresolvable.
    GetGlobal(u32),
    /// `[] -> [ref]`: ResolveBinding of `strings[k]` in the global environment, a Reference
    /// Record whose [[Base]] is the global environment or unresolvable.
    ResolveGlobal(u32),
    /// `[ref] -> [ref, v]`: GetValue of the reference (`#sec-getvalue`).
    GetGlobalRef(u32),
    /// `[ref, v] -> [v]`: PutValue (`#sec-putvalue`): to an unresolvable reference a
    /// `ReferenceError` in strict code, a Set on the global object otherwise.
    PutGlobalRef(u32),
    /// `[] -> [s]`: `typeof` of `strings[k]` resolved in the global environment;
    /// `"undefined"` when it is unresolvable (`#sec-typeof-operator`).
    TypeofGlobal(u32),
    /// `[] -> [b]`: `delete` of `strings[k]` resolved in the global environment: `true` when it
    /// is unresolvable, DeleteBinding of the global environment otherwise
    /// (`#sec-delete-operator-runtime-semantics-evaluation`).
    DeleteGlobal(u32),

    // ---- names looked up at run time (decision 3, "Names") -------------------------------------
    /// `[] -> [v]`: ResolveBinding of `strings[k]` through the Environment Records from the
    /// LexicalEnvironment outward (`#sec-resolvebinding`, `#sec-getidentifierreference`), then
    /// GetValue (`#sec-getvalue`): a `ReferenceError` when it is unresolvable. A record whose slots
    /// have no names binds no name a lookup asks for (the compiler names every record a lookup
    /// can find a binding in); the lookup charges one step per record it visits.
    GetName(u32),
    /// `[] -> [ref]`: ResolveBinding of `strings[k]` as [`Instruction::GetName`] does: a Reference
    /// Record whose [[Base]] is the record that binds the name, or unresolvable.
    ResolveName(u32),
    /// `[ref] -> [ref, v]`: GetValue of the reference: GetBindingValue of its record
    /// (`#sec-object-environment-records-getbindingvalue-n-s` for an Object Environment Record).
    GetNameRef(u32),
    /// `[ref, v] -> [v]`: PutValue (`#sec-putvalue`): to an unresolvable reference a
    /// `ReferenceError` in strict code and a Set on the global object otherwise, to a resolved
    /// one SetMutableBinding of its record (an immutable binding: a `TypeError` in strict code).
    PutNameRef(u32),
    /// `[] -> [s]`: `typeof` of `strings[k]` looked up by name; `"undefined"` when it is
    /// unresolvable (`#sec-typeof-operator-runtime-semantics-evaluation`).
    TypeofName(u32),
    /// `[] -> [b]`: `delete` of `strings[k]` looked up by name: `true` when it is unresolvable,
    /// DeleteBinding of its record otherwise (`#sec-delete-operator-runtime-semantics-evaluation`).
    DeleteName(u32),
    /// `[] -> [this, f]`: the function of a call whose callee is `strings[k]` looked up by name
    /// and its this value (`#sec-evaluatecall`): WithBaseObject of the record that binds it, the
    /// binding object of an Object Environment Record of a `with` statement, otherwise
    /// `undefined`.
    GetNameForCall(u32),

    // ---- properties -----------------------------------------------------------------------
    /// `[o] -> [v]`: GetValue of the property reference `o.strings[k]`.
    GetNamed(u32),
    /// `[o, v] -> [v]`: PutValue of the property reference `o.strings[k]`; a failed [[Set]] is a
    /// `TypeError` in strict code.
    PutNamed(u32),
    /// `[o, key] -> [v]`: GetValue of the property reference `o[key]`: ToObject of `o`, then
    /// ToPropertyKey of `key` (`#sec-getvalue`).
    GetIndex,
    /// `[o, key, v] -> [v]`: PutValue of `o[key]`: ToObject of `o`, then ToPropertyKey of `key`
    /// (`#sec-putvalue`; `#sec-evaluate-property-access-with-expression-key`: the key is converted
    /// after the value is evaluated).
    PutIndex,
    /// `[o] -> [v]`: GetValue of the private reference `o.#x` (`#sec-getvalue`, step 3:
    /// ToObject of `o`, then PrivateGet, `#sec-privateget`) whose Private Name is slot `slot` of
    /// the environment `hops` outward, the private record of the class that declares `#x`
    /// (`docs/design/engine.md`, "Private names", items 3 and 5): the field's value, the method,
    /// or the getter called with `o` as `this`; a `TypeError` when `o` has no element of the
    /// name or the accessor has no getter.
    GetPrivate {
        hops: u32,
        slot: u32,
    },
    /// `[o, v] -> [v]`: PutValue of the private reference `o.#x` (`#sec-putvalue`, step 3:
    /// ToObject of `o`, then PrivateSet, `#sec-privateset`), the Private Name found as
    /// [`Instruction::GetPrivate`] finds it: a field takes `v`, the setter of an accessor is
    /// called with `o` as `this` and `v`; a `TypeError` when `o` has no element of the name, for
    /// a method, and for an accessor with no setter.
    SetPrivate {
        hops: u32,
        slot: u32,
    },
    /// `[o] -> [o]`: PrivateMethodOrAccessorAdd (`#sec-privatemethodoraccessoradd`) of the method,
    /// getter or setter whose function is slot `function_slot` of the environment
    /// `function_hops` outward, keyed by the Private Name in slot `slot` of the environment
    /// `hops` outward (both the private record), to `o`: a getter or a setter joins the
    /// accessor of the name that lacks that half, which its partner added just before (the
    /// combined element of ClassDefinitionEvaluation, step 27.e); otherwise an element of the
    /// name already on `o` is a `TypeError`. `room` is the number of elements the adds of this
    /// class level make (its private methods and accessors that are not static, or those that
    /// are, a getter and a setter of one name counted once): an add that finds the list of `o`
    /// full reserves room for exactly `room` elements, so each level of a construction reserves
    /// once and an instance pays for its elements alone.
    ///
    /// The fields are 16 bits wide so the instruction keeps the size of the others. The private
    /// record of a class holds one slot per private identifier and one per private method,
    /// getter or setter function, so its slots are numbered 0 to 65,535 at most: 32,768 private
    /// methods with names of their own fill it. A class with a larger private record, or a
    /// record more than 65,535 environments out, is refused by the compiler
    /// (`CompileError::TooManyInClass`).
    AddPrivateMethod {
        hops: u16,
        slot: u16,
        function_hops: u16,
        function_slot: u16,
        room: u16,
    },
    /// A new Private Name whose [[Description]] is `strings[name]` into slot `slot` of the
    /// LexicalEnvironment, the private record the class's code just pushed: one per private
    /// identifier the class declares, made at each evaluation of the class
    /// (`#sec-runtime-semantics-classdefinitionevaluation`, step 7; `docs/design/engine.md`,
    /// "Private names", item 3).
    NewPrivateName {
        slot: u32,
        name: u32,
    },
    /// `[o, key] -> [o, key']`: the first steps of GetValue of `o[key]` before the reference is
    /// read and written by a compound assignment or an update: a `TypeError` when `o` is
    /// `undefined` or `null` (ToObject), then `key'` is ToPropertyKey of `key`, so the key is
    /// converted once.
    PropertyKey,
    /// `[o] -> [b]`: `delete o.strings[k]` (`#sec-delete-operator-runtime-semantics-evaluation`);
    /// `false` from [[Delete]] is a `TypeError` in strict code.
    DeleteNamed(u32),
    /// `[o, key] -> [b]`: `delete o[key]`.
    DeleteIndex,

    // ---- SuperProperty (`#sec-super-keyword`) -----------------------------------------------
    // A Super Reference on the stack is the receiver, the key of `super[expression]` and the
    // base: `[this, base]` for `super.name`, `[this, key, base]` for `super[expression]`, made
    // by `This`, the key's expression and `SuperBase`, in that order
    // (`#sec-super-keyword-runtime-semantics-evaluation`).
    /// `[] -> [base]`: GetSuperBase (`#sec-getsuperbase`) in MakeSuperPropertyReference
    /// (`#sec-makesuperpropertyreference`): the [[Prototype]] of the [[HomeObject]] of the
    /// running frame's function, an object or `null`; a frame whose function has none is an
    /// engine fault, which no source the parser admits reaches.
    SuperBase,
    /// `[this, base] -> [v]`: GetValue of the Super Reference `super.strings[k]`: a `TypeError`
    /// when the base is `null` (ToObject), then [[Get]] of the base with `this` as receiver.
    GetSuperNamed(u32),
    /// `[this, key, base] -> [v]`: GetValue of `super[key]`: a `TypeError` when the base is
    /// `null`, then ToPropertyKey of `key`, then [[Get]] with `this` as receiver.
    GetSuperIndex,
    /// `[this, base, v] -> [v]`: PutValue of `super.strings[k]`: a `TypeError` when the base is
    /// `null`, then [[Set]] of the base with `this` as receiver; a failed [[Set]] is a
    /// `TypeError` in strict code.
    PutSuperNamed(u32),
    /// `[this, key, base, v] -> [v]`: PutValue of `super[key]`: a `TypeError` when the base is
    /// `null`, then ToPropertyKey of `key` (after the value was evaluated), then [[Set]] with
    /// `this` as receiver; a failed [[Set]] is a `TypeError` in strict code.
    PutSuperIndex,
    /// `[this, key, base] -> [this, key', base, this, key', base]`: the first steps of GetValue
    /// of `super[key]` before a compound assignment or an update reads and writes it, as
    /// [`Instruction::PropertyKey`] does for `o[key]`: a `TypeError` when the base is `null`,
    /// then `key'` is ToPropertyKey of `key`, so the key is converted once and after the base
    /// was read; the reference is copied for the read.
    SuperKey,
    /// `[this, key] -> [b]`: `delete` of a Super Reference
    /// (`#sec-delete-operator-runtime-semantics-evaluation`, step 5.a): a `ReferenceError`,
    /// after the key expression was evaluated and without converting it; `super.name` pushes
    /// its name as the key.
    DeleteSuper,

    // ---- literals -------------------------------------------------------------------------
    /// `[] -> [o]`: OrdinaryObjectCreate(%Object.prototype%).
    NewObject,
    /// `[] -> [a]`: ArrayCreate(0).
    NewArray,
    /// `[] -> [r]`: a regular expression literal
    /// (`#sec-regular-expression-literals-runtime-semantics-evaluation`): RegExpCreate of the
    /// String constants `strings[body]` and `strings[flags]`, its BodyText and FlagText as
    /// written, in the current realm; the pattern is parsed and compiled again at each
    /// evaluation, a step per code unit of the body charged before the parse.
    NewRegExp {
        body: u32,
        flags: u32,
    },
    /// `[o, v] -> [o]`: CreateDataPropertyOrThrow(o, `strings[k]`, v)
    /// (`#sec-object-initializer-runtime-semantics-propertydefinitionevaluation`).
    DefineField(u32),
    /// `[o, v] -> [o]`: PrivateFieldAdd (`#sec-privatefieldadd`) of the private field whose
    /// Private Name is slot `slot` of the environment `hops` outward (the private record) to `o`
    /// with value `v`, the step of DefineField (`#sec-definefield`, step 6) for a private name:
    /// a `TypeError` when `o` has an element of the name already; [[Extensible]] is not read.
    /// `room` is the number of elements the adds of this class level make, its private methods,
    /// accessors and fields counted together (those that are not static, or those that are), as
    /// [`Instruction::AddPrivateMethod`] carries it: whichever add of the level finds the list of
    /// `o` full reserves room for exactly `room` elements. 16-bit fields, as that instruction's.
    AddPrivateField {
        hops: u16,
        slot: u16,
        room: u16,
    },
    /// `[o, f] -> [o]`: the getter `f` as property `strings[k]`, enumerable and configurable
    /// (`#sec-runtime-semantics-methoddefinitionevaluation`).
    DefineGetter(u32),
    /// `[o, f] -> [o]`: the setter `f` as property `strings[k]`.
    DefineSetter(u32),
    /// `[o, f] -> [o]`: the plain method `f` (a closure of kind method) with `o` as its
    /// [[HomeObject]] (MakeMethod), then a data property `strings[k]` of `o` with value `f`,
    /// writable, enumerable and configurable (`#sec-runtime-semantics-definemethod`,
    /// `#sec-definemethodproperty`).
    DefineMethod(u32),
    /// `[o, v] -> [o]`: `__proto__: v` in an object literal: o.[[SetPrototypeOf]](v) when `v` is
    /// an Object or `null`, nothing otherwise.
    InitProto,
    /// `[] -> [p]`: the prototype of ClassDefinitionEvaluation
    /// (`#sec-runtime-semantics-classdefinitionevaluation`, step 8 for a class without
    /// heritage): OrdinaryObjectCreate(protoParent), protoParent `%Object.prototype%` of the
    /// current realm.
    ClassPrototype,
    /// `[h] -> [c, p]`: the ClassHeritage of ClassDefinitionEvaluation (steps 8.d to 8.h and
    /// 10) with the value `h` of its expression: for `null` protoParent `null` and
    /// constructorParent `c` `%Function.prototype%` of the current realm; a `TypeError` when `h`
    /// is no constructor; else protoParent Get(h, "prototype"), a `TypeError` when it is
    /// neither an object nor `null`, and `c` is `h`. `p` is OrdinaryObjectCreate(protoParent).
    ClassHeritage,
    /// `[p] -> [p, F]`: the class constructor F made from template `functions[function]` in the
    /// LexicalEnvironment (steps 14 to 18): its [[HomeObject]] `p`, its name and `length` from
    /// the template, its box of kind derived when `derived` and base otherwise (MakeClassConstructor,
    /// `#sec-makeclassconstructor`); then MakeConstructor(F, false, p), F's `prototype`
    /// { [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: false }, and
    /// CreateMethodProperty(p, "constructor", F) (step 19). When `derived`, `[c, p] -> [p, F]`:
    /// F's [[Prototype]] is constructorParent `c`, which [`Instruction::ClassHeritage`] left.
    MakeClassConstructor {
        function: u32,
        derived: bool,
    },
    /// `[h, f] -> [h]`: ClassElementEvaluation of a method (`#sec-runtime-semantics-classelementevaluation`,
    /// `#sec-runtime-semantics-methoddefinitionevaluation`): MakeMethod(f, h), then
    /// DefineMethodProperty(h, `strings[k]`, f, false): a data property { [[Writable]]: true,
    /// [[Enumerable]]: false, [[Configurable]]: true } by DefinePropertyOrThrow. `h` is the
    /// prototype, or F for a static method.
    DefineClassMethod(u32),
    /// `[h, f] -> [h]`: the getter `f` of a class as property `strings[k]` of `h`, MakeMethod
    /// with `h`, { [[Enumerable]]: false, [[Configurable]]: true }, by DefinePropertyOrThrow.
    DefineClassGetter(u32),
    /// `[h, f] -> [h]`: the setter `f` of a class, as [`Instruction::DefineClassGetter`].
    DefineClassSetter(u32),
    /// `[h, k, f] -> [h]`: [`Instruction::DefineClassMethod`] with the property key `k`
    /// [`Instruction::ToPropertyKey`] made, after SetFunctionName(f, k).
    DefineClassComputedMethod,
    /// `[h, k, f] -> [h]`: [`Instruction::DefineClassGetter`] with the key `k`, after
    /// SetFunctionName(f, k, "get").
    DefineClassComputedGetter,
    /// `[h, k, f] -> [h]`: [`Instruction::DefineClassSetter`] with the key `k`, after
    /// SetFunctionName(f, k, "set").
    DefineClassComputedSetter,
    /// `[F] -> [F]`: the initializer of the instance elements of the class (`docs/design/engine.md`,
    /// "Classes", item 4), made from template `functions[f]` as a method whose home object is
    /// F's [[HomeObject]], the prototype, and stored in F's box.
    StoreInitializer(u32),
    /// `[h] -> [h, m]`: a method of template `functions[f]` with [[HomeObject]] `h`, made in the
    /// LexicalEnvironment: the function of a run of static fields or of a static block, which
    /// the class-definition code calls with `this` F ("Classes", item 4).
    MakeMethod(u32),
    /// `[o] -> [r]`: InitializeInstanceElements(o, F) (`#sec-initializeinstanceelements`), F the
    /// running frame's function: a call frame of the initializer in F's box with `this` o and no
    /// arguments, whose return pushes `undefined`; `undefined` at once when the box holds none.
    InitInstance,
    /// `[] -> []`: the running frame's code is strict mode code from the next instruction on
    /// when the operand is `true`, and not when it is `false` (`#sec-strict-mode-code`: "All
    /// parts of a ClassDeclaration or a ClassExpression are strict mode code";
    /// `docs/design/engine.md`, "Classes"). Emitted only in non-strict code: `true` where the
    /// code of a class starts, `false` where it ends and where a return completion leaves it
    /// for a `finally` block or the end of the frame (the `return` of a `yield` in a computed
    /// key). A class inside the code of a class emits none. The heritage, once compiled, lies
    /// between the two.
    SetStrict(bool),
    /// `[k, p, F] -> [k, p, F]`: SetFunctionName(F, k) of the anonymous class F whose name
    /// NamedEvaluation gives at run time, the property key `k` under its prototype `p`
    /// (`#sec-runtime-semantics-classdefinitionevaluation`, SetFunctionName(F, className) after
    /// MakeClassConstructor(F) and before any element is defined): the class under a computed
    /// key of an object literal.
    SetClassName,
    /// `[a, v] -> [a]`: CreateDataPropertyOrThrow(a, ToString(n), v)
    /// (`#sec-runtime-semantics-arrayaccumulation`).
    DefineIndex(u32),
    /// `[a] -> [a]`: Set(a, "length", n, true), for a run of elisions.
    ArrayLength(u32),
    /// `[v] -> [k]`: ToPropertyKey (`#sec-topropertykey`) of a ComputedPropertyName, at once after
    /// its expression (`#sec-object-initializer-runtime-semantics-evaluation`,
    /// ComputedPropertyName): `k` is a String or a Symbol.
    ToPropertyKey,
    /// `[o, k, v] -> [o]`: CreateDataPropertyOrThrow(o, k, v) for `[key]: value`
    /// (`#sec-object-initializer-runtime-semantics-propertydefinitionevaluation`).
    DefineComputedField,
    /// `[o, k, f] -> [o]`: SetFunctionName(f, k, "get"), then the getter `f` as property `k`,
    /// enumerable and configurable (`#sec-runtime-semantics-methoddefinitionevaluation`).
    DefineComputedGetter,
    /// `[o, k, f] -> [o]`: SetFunctionName(f, k, "set"), then the setter `f` as property `k`.
    DefineComputedSetter,
    /// `[o, k, f] -> [o]`: MakeMethod(f, o), SetFunctionName(f, k), then a data property `k` of
    /// `o` with value `f`, writable, enumerable and configurable
    /// (`#sec-runtime-semantics-definemethod`, `#sec-definemethodproperty`).
    DefineComputedMethod,
    /// `[k, f] -> [k, f]`: SetFunctionName(f, k) (`#sec-setfunctionname`) of the anonymous
    /// function definition `f`, the value of `[key]: value` (NamedEvaluation with the key,
    /// `#sec-object-initializer-runtime-semantics-propertydefinitionevaluation` step 5).
    SetFunctionName,
    /// `[o, v] -> [o]`: CopyDataProperties(o, v, an empty list) (`#sec-copydataproperties`) of
    /// `PropertyDefinition : ... AssignmentExpression`: nothing for `undefined` and `null`.
    CopyDataProperties,
    /// `[a, v] -> [a]`: ArrayAccumulation of a SpreadElement
    /// (`#sec-runtime-semantics-arrayaccumulation`): GetIterator(v, sync), then each value of
    /// IteratorStepValue until the iterator is done, CreateDataPropertyOrThrow(a, ToString(len),
    /// value) at the length `len` of `a`; one step per value, the record held on the kept stack
    /// while `next` runs, the iterator never closed (`docs/design/engine.md`, decision 3, "The
    /// iterator of `for`-`of`, of an array pattern and of a spread", item 5). The same builds
    /// the argument list of a call with a spread.
    SpreadArray,
    /// `[a, v] -> [a]`: CreateDataPropertyOrThrow(a, ToString(len), v) at the length `len` of
    /// `a`: an element after a spread element, whose index only the run knows.
    ArrayAppend,
    /// `[a] -> [a]`: Set(a, "length", len + n, true) of the length `len` of `a`: a run of `n`
    /// elisions after a spread element.
    ArrayGrow(u32),

    // ---- operators ------------------------------------------------------------------------
    /// `[v] -> [s]`: `typeof` (`#sec-typeof-operator`).
    Typeof,
    /// `[v] -> [n]`: unary `+`, ToNumber (`#sec-unary-plus-operator`).
    ToNumber,
    /// `[v] -> [n]`: unary `-` (`#sec-unary-minus-operator`).
    Negate,
    /// `[v] -> [n]`: `~` (`#sec-bitwise-not-operator`).
    BitNot,
    /// `[v] -> [b]`: `!` (`#sec-logical-not-operator`).
    Not,
    /// `[v] -> [n]`: ToNumeric (`#sec-tonumeric`).
    ToNumeric,
    /// `[n] -> [n + 1]`, of a numeric value (`#sec-postfix-increment-operator`).
    Increment,
    /// `[n] -> [n - 1]`, of a numeric value.
    Decrement,
    /// `[a, b] -> [a * b]`, ApplyStringOrNumericBinaryOperator
    /// (`#sec-applystringornumericbinaryoperator`); likewise `Div` to `UShr` and `BitAnd` to
    /// `BitOr`, `Exp` the `**` of `#sec-exp-operator`.
    Mul,
    Div,
    Rem,
    Exp,
    Add,
    Sub,
    Shl,
    Shr,
    UShr,
    /// `[a, b] -> [a < b]` (`#sec-relational-operators-runtime-semantics-evaluation`).
    Lt,
    Gt,
    LtEq,
    GtEq,
    /// `[a, b] -> [r]`: InstanceofOperator (`#sec-instanceofoperator`).
    InstanceOf,
    /// `[a, b] -> [r]`: `a in b`, a `TypeError` when `b` is not an Object.
    In,
    /// `[o] -> [b]`: `#x in o` (`#sec-relational-operators-runtime-semantics-evaluation`,
    /// RelationalExpression : PrivateIdentifier `in` ShiftExpression), `o` the value of the
    /// ShiftExpression: a `TypeError` when `o` is not an Object, otherwise whether
    /// PrivateElementFind (`#sec-privateelementfind`) finds the Private Name in slot `slot` of
    /// the environment `hops` outward (the private record of the innermost class that declares
    /// `#x`) among `o`'s private elements, a field, a method or an accessor. No internal method
    /// of `o` runs, so a `Proxy` answers by its own elements and no trap is called.
    PrivateIn {
        hops: u32,
        slot: u32,
    },
    /// `[a, b] -> [r]`: IsLooselyEqual (`#sec-islooselyequal`).
    Eq,
    NotEq,
    /// `[a, b] -> [r]`: IsStrictlyEqual (`#sec-isstrictlyequal`).
    StrictEq,
    StrictNotEq,
    BitAnd,
    BitXor,
    BitOr,

    // ---- calls ----------------------------------------------------------------------------
    /// `[this, f, a1 .. an] -> [v]`: EvaluateCall (`#sec-evaluatecall`): a `TypeError` when `f`
    /// is not callable, then Call(f, this, «a1 .. an»).
    Call(u32),
    /// `[this, f, a1 .. an] -> [v]`: a call that scope analysis marked as a direct `eval`
    /// (`#sec-function-calls-runtime-semantics-evaluation`, step 6): when `f` is `%eval%` of the
    /// current realm (SameValue), PerformEval (`#sec-performeval`) of `a1`, or `undefined` with
    /// no argument, with the strictness of the calling code and `direct`, the eval code running
    /// in a frame of its own with the caller's `this`, LexicalEnvironment and
    /// VariableEnvironment; otherwise `Call(n)`.
    CallEval(u32),
    /// `[f, a1 .. an] -> [v]`: EvaluateNew (`#sec-evaluatenew`): a `TypeError` when `f` is not a
    /// constructor, then Construct(f, «a1 .. an»).
    New(u32),
    /// `[this, f, args] -> [v]`: `Call(n)` with the elements of the Array `args` as the
    /// arguments, the list ArgumentListEvaluation of `Arguments` with a spread element made
    /// (`#sec-runtime-semantics-argumentlistevaluation`), built by [`Instruction::NewArray`],
    /// [`Instruction::ArrayAppend`] and [`Instruction::SpreadArray`].
    CallSpread,
    /// `[this, f, args] -> [v]`: `CallEval(n)` with the elements of `args`: a direct `eval` of
    /// its first element, or `undefined` when it has none.
    CallEvalSpread,
    /// `[this, f, a1 .. an] -> [v]`: `Call(n)` of a call in tail position of strict function code
    /// (`#sec-tail-position-calls`, `#sec-preparefortailcall`): when `f` is an ECMAScript
    /// function and the running frame is a plain call frame, the frame of the call replaces the
    /// running frame; otherwise it is `Call(n)` and the `Return` after it runs.
    TailCall(u32),
    /// `[this, f, a1 .. an] -> [v]`: `CallEval(n)` in tail position: the direct `eval` when `f` is
    /// `%eval%` of the current realm (no tail call), otherwise `TailCall(n)`.
    TailCallEval(u32),
    /// `[this, f, args] -> [v]`: `CallSpread` in tail position, as `TailCall(n)`.
    TailCallSpread,
    /// `[this, f, args] -> [v]`: `CallEvalSpread` in tail position, as `TailCallEval(n)`.
    TailCallEvalSpread,
    /// `[f, args] -> [v]`: `New(n)` with the elements of `args`.
    NewSpread,
    /// `[] -> [c]`: GetSuperConstructor (`#sec-getsuperconstructor`): the [[GetPrototypeOf]] of
    /// the running frame's function, the derived constructor GetThisEnvironment answers (for an
    /// arrow function and eval code the function they stand for), before the arguments of a
    /// SuperCall are evaluated (`docs/design/engine.md`, "Classes", item 7).
    GetSuperConstructor,
    /// `[c, a1 .. an] -> [r]`: SuperCall (`#sec-super-keyword-runtime-semantics-evaluation`,
    /// steps 5 and 6): a `TypeError` when `c` is not a constructor, then Construct(c,
    /// «a1 .. an», NewTarget) with the running frame's NewTarget, `r` its result. An ECMAScript
    /// constructor runs in a frame of this loop, as `New(n)` makes one; any other constructor
    /// is constructed from Rust.
    SuperCall(u32),
    /// `[c, args] -> [r]`: `SuperCall(n)` with the elements of the Array `args`.
    SuperCallSpread,
    /// `[c] -> [r]`: `SuperCall(n)` with the arguments the call kept in the frame's local slots
    /// from slot `n` on (the default derived constructor, ClassDefinitionEvaluation step 14.a:
    /// the arguments passed on as they are, no iterator read), a step per argument.
    SuperCallKept(u32),
    /// `[r] -> [r]`: BindThisValue (`#sec-bindthisvalue`) of the `this` binding of a derived
    /// constructor in local slot `n` ("Classes", item 6): a `ReferenceError` when it is
    /// initialized already, else it is initialized with `r`.
    BindThis(u32),
    /// `[r] -> [r]`: `BindThis` of the binding in slot `slot` of the environment `hops` records
    /// out from the LexicalEnvironment (an arrow function or a direct `eval` reaches it).
    BindThisEnv {
        hops: u32,
        slot: u32,
    },
    /// `[r] -> [r]`: `BindThis` of the binding `strings[k]` (`this`) looked up by name from the
    /// LexicalEnvironment, for eval code whose context has inDerivedConstructor.
    BindThisName(u32),
    /// The frame's `this` becomes the value of the `this` binding of a derived constructor in
    /// local slot `n` when it is initialized, `undefined` otherwise; it throws nothing. It runs
    /// before every `Return` of a derived constructor ("Classes", item 8), whose return rule
    /// reads the frame's `this`.
    KeepThis(u32),
    /// `KeepThis` of the binding in slot `slot` of the environment `hops` records out.
    KeepThisEnv {
        hops: u32,
        slot: u32,
    },

    // ---- control --------------------------------------------------------------------------
    /// Continues at instruction `t`, which is after this one.
    Jump(u32),
    /// `[v] -> []`: continues at `t`, after this one, when ToBoolean(v) is true.
    JumpIfTrue(u32),
    /// `[v] -> []`: continues at `t`, after this one, when ToBoolean(v) is false.
    JumpIfFalse(u32),
    /// Continues at instruction `t`, which is this one or before it. The step budget and the
    /// interrupt are checked here (decision 3).
    LoopJump(u32),
    /// `[d, v] -> [d]` or `[]`: when IsStrictlyEqual(d, v) is true both are dropped and the run
    /// continues at `t`, after this one (`#sec-runtime-semantics-caseblockevaluation`).
    CaseJump(u32),
    /// `[v] -> [e]`: ForIn/OfHeadEvaluation for `enumerate` (`#sec-runtime-semantics-forinofheadevaluation`):
    /// for `undefined` or `null` an enumerator that yields nothing (the statement then completes
    /// like the break completion the clause returns), otherwise EnumerateObjectProperties of
    /// ToObject(v) (`#sec-enumerate-object-properties`).
    ForInStart,
    /// `[e] -> [e, key]`, or `[e]` and a jump to `t`, after this one, when the enumerator is done.
    ForInNext(u32),
    /// `[v] -> [i]`: ForIn/OfHeadEvaluation for `iterate`
    /// (`#sec-runtime-semantics-forinofheadevaluation`, step 7.b): the Iterator Record of
    /// GetIterator(v, sync) (`#sec-getiterator`), a `TypeError` when `v` is not iterable.
    GetIterator,
    /// `[i] -> [i, v]`, or `[i]` and a jump to `t`, after this one, when the iterator is done:
    /// IteratorStepValue (`#sec-iteratorstepvalue`), a call of [[NextMethod]]. A throw of it,
    /// a result that is not an object, and a throw while "done" or "value" is read set the
    /// record's [[Done]].
    IteratorStep(u32),
    /// `[i, v, tag] -> [i, v, tag]`: IteratorClose (`#sec-iteratorclose`) of the record under a
    /// completion record, unless its [[Done]] is set, which it then sets: with the throw
    /// completion for [`TAG_THROW`], whose throw then stands, and with a normal completion for
    /// every other tag, whose completion a throw of `return`, or a result of it that is no
    /// object, replaces.
    IteratorClose,
    /// `[v] -> [i]`: ForIn/OfHeadEvaluation for `async-iterate`
    /// (`#sec-runtime-semantics-forinofheadevaluation`, step 7.a): the Iterator Record of
    /// GetIterator(v, async) (`#sec-getiterator`): the method of `%Symbol.asyncIterator%`, or,
    /// when there is none, CreateAsyncFromSyncIterator (`#sec-createasyncfromsynciterator`) of
    /// the sync iterator; a `TypeError` when `v` has neither method.
    GetAsyncIterator,
    /// `[i] -> [i, r]`: the call of [[NextMethod]] of the record `i` with [[Iterator]] as the
    /// this value and no argument (ForIn/OfBodyEvaluation, step 6.a,
    /// `#sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset`),
    /// its result `r`, which an [`Instruction::Await`] after it awaits (step 6.b). A throw of it
    /// leaves the loop with no close.
    AsyncIteratorNext,
    /// `[i, r] -> [i, v]`, or `[i]` and a jump to `t`, after this one, when the iterator is done:
    /// the check of the awaited result `r` of `next` (ForIn/OfBodyEvaluation, steps 6.c to 6.f):
    /// a `TypeError` when it is not an Object, then IteratorComplete (`#sec-iteratorcomplete`),
    /// whose true sets the record's [[Done]], then IteratorValue (`#sec-iteratorvalue`). A throw
    /// of it leaves the loop with no close.
    AsyncIteratorStep(u32),
    /// `[i, v, tag] -> [i, v, tag, r]`, or `[i, v, tag]` and a jump to `t`, after this one:
    /// AsyncIteratorClose (`#sec-asynciteratorclose`, steps 3 and 4) of the record under a
    /// completion record, unless its [[Done]] is set, which it then sets: GetMethod(iterator,
    /// "return") (`#sec-getmethod`) and, unless it is `undefined` (the jump), its call with no
    /// argument, whose result `r` an [`Instruction::Await`] after it awaits (step 4.d). For
    /// [`TAG_THROW`] a throw of GetMethod or of the call is dropped with the jump, and the
    /// completion stands; for every other tag it replaces the completion.
    AsyncIteratorClose(u32),
    /// `[i, v, tag, r, rtag] -> [i, v, tag]`: the end of AsyncIteratorClose
    /// (`#sec-asynciteratorclose`, steps 5 to 8) with the awaited result `r` of `return` and its
    /// tag: for a completion of [`TAG_THROW`] nothing; otherwise a throw of `r` for an `rtag` of
    /// [`TAG_THROW`], and a `TypeError` when `r` is not an Object.
    AsyncIteratorClosed,
    /// `[..] -> [.., r]`: the DisposeCapability of a scope that holds `using` declarations,
    /// created when the scope is entered (`#sec-block-runtime-semantics-evaluation`, "Let
    /// disposeCapability be NewDisposeCapability()"): an empty resource list `r`, an entry of
    /// the operand stack for the whole scope, under what the scope's code pushes.
    PushResources,
    /// `[.., r, v] -> [.., r, v]`: AddDisposableResource (`#sec-adddisposableresource`) of the
    /// value `v` to the list `r` under it, with the hint `sync-dispose` for `false` and
    /// `async-dispose` for `true`: null and undefined add nothing for `sync-dispose`, any other
    /// value without a dispose method is a `TypeError`. It follows the evaluation of the
    /// initializer of a `using` binding and precedes the binding's initialization
    /// (`#sec-let-and-const-declarations-runtime-semantics-evaluation`).
    AddDisposable(bool),
    /// `[r, v, tag] -> [r, v, tag]`: DisposeResources (`#sec-disposeresources`) of the list `r`
    /// with the completion record `v`, `tag` (a throw for [`TAG_THROW`], any other tag is a
    /// completion that is no throw): the methods run in reverse order, and a throw of a method
    /// replaces `v` and `tag` with a throw, as a SuppressedError of it and the pending throw
    /// when one is pending. A termination ends the run at once. It stands where the block of a
    /// `finally` would, at the entry the scope's exits go to.
    DisposeResources,
    /// `[r, v, tag] -> [r, v, tag]`: the start of DisposeResources (`#sec-disposeresources`) for
    /// a scope that holds an `await using` declaration: the list `r` and the completion record
    /// `v`, `tag` (a throw for [`TAG_THROW`], any other tag a completion that is no throw) become
    /// the progress of the async disposal, which the entry `r` of the scope holds until the
    /// disposal ends. No method runs yet.
    DisposeAsyncBegin,
    /// `[r, v, tag] -> [r, v, tag, x]`, or to the target `done` with `[r, v, tag]`: the next round
    /// of the async disposal of the list `r`. It runs methods in reverse order until one must be
    /// awaited and pushes the value `x` to await (the result of the method, or undefined for
    /// the await of a scope with a resource that has no method), which the [`Instruction::Await`]
    /// after it awaits; or the list is over, the progress dropped, and the completion DisposeResources
    /// returns stands as `v`, `tag` (a throw of a method replaced the pending one), at `done`. A
    /// termination of a method ends the run at once.
    DisposeAsyncNext(u32),
    /// `[r, v, tag, r2, tag2] -> [r, v, tag]`: the settlement of the await `x` of the round before:
    /// `r2` is what it fulfilled with, or, for [`TAG_THROW`] as `tag2`, the reason it rejected
    /// with. A rejection of the result of a method is a throw of that method, chained into the
    /// pending throw as a SuppressedError over it. The throw of PromiseResolve in the await arrives
    /// here the same way, through a handler whose region is the [`Instruction::Await`] alone.
    DisposeAsyncResume,
    /// `[v] -> `: throws `v`.
    Throw,
    /// Throws a `SyntaxError` of the current realm with the message `strings[k]`: evaluating a
    /// part of the language that its slice does not have yet (design, "A part before its slice").
    ThrowSyntaxError(u32),
    /// Throws a `ReferenceError` of the current realm with the message `strings[k]`: the
    /// reference of a call used as an assignment, update or loop target, which the call already
    /// evaluated, is put or read in non-strict code
    /// (`#sec-runtime-errors-for-function-call-assignment-targets`).
    ThrowReferenceError(u32),
    /// `[v] -> `: returns `v` from the frame.
    Return,
    /// A new declarative environment of `n` slots, whose outer is the LexicalEnvironment,
    /// becomes the LexicalEnvironment (`#sec-runtime-semantics-catchclauseevaluation`).
    PushEnv(u32),
    /// A new declarative environment whose slots are named by `scopes[t]` of the running code
    /// (a [`Code`] or [`FunctionTemplate`] table), one slot per name, whose outer is the
    /// LexicalEnvironment, becomes the LexicalEnvironment: the environment of a `catch` clause
    /// that encloses a `with` statement, whose binding a lookup by name can reach.
    PushNamedEnv(u32),
    /// `[v] -> []`: the start of a `with` statement
    /// (`#sec-with-statement-runtime-semantics-evaluation`): ToObject(v), a `TypeError` for
    /// `undefined` and `null`, then NewObjectEnvironment(obj, true, LexicalEnvironment)
    /// (`#sec-newobjectenvironment`) becomes the LexicalEnvironment. It counts as an environment
    /// of [`Instruction::PopEnv`] and of a handler's `envs`, as `PushEnv` does.
    PushWith,
    /// The outer environment of the LexicalEnvironment becomes the LexicalEnvironment.
    PopEnv,
    /// `[] -> [tag]`: the tag of a completion record.
    Tag(u32),
    /// `[v, tag] -> [v]` and a jump to `target`, after this one, when the tag is `tag`;
    /// otherwise nothing.
    JumpIfTag {
        tag: u32,
        target: u32,
    },
    /// `[v, tag] -> []`: the end of a `finally` block for a normal completion (continue with the
    /// next instruction) or a throw completion (throw `v`).
    EndFinally,
    /// `[] -> [v]`: the completion value register of a script.
    LoadCompletion,
    /// `[v] -> []`: stores into the completion value register of a script.
    StoreCompletion,

    // ---- parameters of a list that is not simple ----------------------------------------
    /// `[] -> [v]`: the argument the call kept at local slot `n`
    /// ([`FunctionTemplate::binds_parameters`]), `undefined` when the call passed none there
    /// (IteratorBindingInitialization of a `FormalParameter` with the list iterator of the
    /// arguments, `#sec-runtime-semantics-iteratorbindinginitialization`).
    Argument(u32),
    /// `[v] -> [v]` and a jump to `t`, after this one, when `v` is not `undefined`; otherwise
    /// `[v] -> []`: the test before the `Initializer` of a parameter.
    JumpIfNotUndefined(u32),
    /// `[v] -> [v]` and a jump to `t`, after this one, when `v` is `undefined` or `null`, tested
    /// strictly (`v === undefined || v === null`, not `v == null`: an Object with [[IsHTMLDDA]] is
    /// neither, `#sec-IsHTMLDDA-internal-slot`); otherwise `[v] -> [v]` and the run goes on: the
    /// test of `??`, `??=` and of each `?.` (`#sec-binary-logical-operators-runtime-semantics-evaluation`,
    /// `#sec-optional-chaining-evaluation`).
    JumpIfNullish(u32),
    /// `[] -> [a]`: a rest parameter, CreateArrayFromList (`#sec-createarrayfromlist`) of the
    /// arguments the call kept from local slot `n` on, a step per element and the Array charged
    /// to the memory budget.
    RestArguments(u32),
    /// A new declarative environment whose slots are named by `scopes[t]`, whose outer is the
    /// LexicalEnvironment, becomes the LexicalEnvironment and the VariableEnvironment: the
    /// record of the `var` names of the body of a function whose parameters have an
    /// initializer (`#sec-functiondeclarationinstantiation`, step 28), where a direct `eval` of
    /// the body adds its `var` names. It counts as an environment of a handler's `envs`.
    PushVarEnv(u32),

    // ---- lexical bindings (`let` and `const`) --------------------------------------------------
    /// Local slot `n` becomes uninitialized: the entry of the scope of a `let` or `const`
    /// binding that some access checks (`#sec-blockdeclarationinstantiation`).
    Uninitialize(u32),
    /// Slot `slot` of the environment `hops` records out from the LexicalEnvironment becomes
    /// uninitialized: the first instruction of a derived constructor whose `this` binding lives
    /// in its function environment ("Classes", item 6), before the parameters are bound.
    UninitializeEnv {
        hops: u32,
        slot: u32,
    },
    /// A new declarative environment of one uninitialized slot per name of `scopes[t]` of the
    /// running code, which names its slots, whose outer is the LexicalEnvironment, becomes the
    /// LexicalEnvironment: BlockDeclarationInstantiation of a block, a case block, a `for` or
    /// for-in head or a function body whose bindings a closure or a lookup by name reaches. It
    /// counts as an environment of [`Instruction::PopEnv`] and of a handler's `envs`.
    PushLexicalEnv(u32),
    /// CreatePerIterationEnvironment (`#sec-createperiterationenvironment`): a new declarative
    /// environment with the names of the LexicalEnvironment's slots and a copy of their values,
    /// whose outer is the LexicalEnvironment's outer, replaces the LexicalEnvironment. One step
    /// per slot copied.
    CopyEnv,
    /// `[] -> [v]`: local slot `slot`, a `ReferenceError` naming `strings[name]` when it is
    /// uninitialized (`#sec-declarative-environment-records-getbindingvalue-n-s`, step 2).
    GetLocalChecked {
        slot: u32,
        name: u32,
    },
    /// `[v] -> [v]`: stores into local slot `slot`, a `ReferenceError` naming `strings[name]`
    /// when it is uninitialized (`#sec-declarative-environment-records-setmutablebinding-n-v-s`,
    /// step 3).
    SetLocalChecked {
        slot: u32,
        name: u32,
    },
    /// `[] -> [v]`: slot `slot` of the environment `hops` outward, a `ReferenceError` naming the
    /// slot's name when it is uninitialized.
    GetEnvChecked {
        hops: u32,
        slot: u32,
    },
    /// `[v] -> [v]`: stores into slot `slot` of the environment `hops` outward, a
    /// `ReferenceError` naming the slot's name when it is uninitialized.
    SetEnvChecked {
        hops: u32,
        slot: u32,
    },
    /// `[v] -> [v]`: SetMutableBinding of the `const` binding in local slot `slot`, named
    /// `strings[name]`: a `ReferenceError` when it is uninitialized, otherwise a `TypeError`, in
    /// any code (`#sec-declarative-environment-records-setmutablebinding-n-v-s`, steps 3 and 5;
    /// CreateImmutableBinding(N, true)).
    AssignConstLocal {
        slot: u32,
        name: u32,
    },
    /// `[v] -> [v]`: the same for the `const` binding in slot `slot` of the environment `hops`
    /// outward, named by the slot's name.
    AssignConstEnv {
        hops: u32,
        slot: u32,
    },
    /// `[v] -> [v]`: InitializeBinding of the lexical binding `strings[k]` of the global
    /// environment's [[DeclarativeRecord]] (`#sec-declarative-environment-records-initializebinding-n-v`),
    /// which GlobalDeclarationInstantiation created (step 15): the evaluation of a `let` or
    /// `const` declaration of a script.
    InitGlobal(u32),

    // ---- object patterns ------------------------------------------------------------------
    /// `[v] -> [v]`: RequireObjectCoercible (`#sec-requireobjectcoercible`) of the value an
    /// object pattern destructures, a `TypeError` for `undefined` and `null`
    /// (`#sec-runtime-semantics-bindinginitialization`,
    /// `#sec-runtime-semantics-destructuringassignmentevaluation`).
    RequireObjectCoercible,
    /// `[v, r1..rn] -> [v, r1..rn, x]` with `depth` n: `x` is GetV(`v`, `strings[name]`)
    /// (`#sec-getv`), the read of one property of an object pattern, after the reference of its
    /// target (`#sec-runtime-semantics-keyedbindinginitialization`,
    /// `#sec-runtime-semantics-keyeddestructuringassignmentevaluation`).
    PatternGet {
        depth: u32,
        name: u32,
    },
    /// `[v, k1..kj, k, r1..rn] -> [v, k1..kj, k, r1..rn, x]` with `depth` n and `kept` j: `x` is
    /// GetV(`v`, `k`), `k` a property key, the read of a property whose key is computed or whose
    /// pattern has a rest property; the keys stay. The keys of the properties before a rest
    /// property are its excluded names
    /// (`#sec-destructuring-binding-patterns-runtime-semantics-propertybindinginitialization`,
    /// `#sec-runtime-semantics-propertydestructuringassignmentevaluation`).
    PatternGetKey {
        depth: u32,
        kept: u32,
    },
    /// `[v, k1..kj, r1..rn] -> [v, k1..kj, r1..rn, rest]` with `depth` n and `kept` j: `rest` is
    /// a new ordinary object that CopyDataProperties(rest, v, the list k1..kj) filled, the value of
    /// a rest property `...target` after the reference of its target
    /// (`#sec-destructuring-binding-patterns-runtime-semantics-restbindinginitialization`,
    /// `#sec-runtime-semantics-restdestructuringassignmentevaluation`).
    ObjectRest {
        depth: u32,
        kept: u32,
    },

    // ---- array patterns -------------------------------------------------------------------
    /// `[i, r1..rn] -> [i, r1..rn, x]` with `depth` n: the next value of the Iterator Record
    /// `i` of an array pattern, after the reference of the element's target: IteratorStepValue
    /// (`#sec-iteratorstepvalue`) unless [[Done]] is set, `x` its value, or `undefined` once the
    /// iterator is done (`#sec-runtime-semantics-iteratorbindinginitialization`,
    /// `#sec-runtime-semantics-iteratordestructuringassignmentevaluation`). A throw of `next`,
    /// a result that is no object, done, and a throw while "done" or "value" is read set
    /// [[Done]].
    PatternStep(u32),
    /// `[i] -> [i]`: an elision of an array pattern, IteratorStep (`#sec-iteratorstep`) unless
    /// [[Done]] is set, its value not read.
    PatternSkip,
    /// `[i, r1..rn] -> [i, r1..rn, a]` with `depth` n: the rest element of an array pattern, a
    /// new Array of the values IteratorStepValue answers until the iterator is done, one step
    /// per value; [[Done]] is set after it.
    PatternRest(u32),

    // ---- templates ------------------------------------------------------------------------
    /// `[v] -> [s]`: ToString (`#sec-tostring`) of a substitution of a template literal
    /// (`#sec-template-literals-runtime-semantics-evaluation`): an object gives ToPrimitive with
    /// hint string, so its `toString` is asked first.
    ToString,
    /// `[] -> [t]`: GetTemplateObject (`#sec-gettemplateobject`) of tagged template site `k` of
    /// the code ([`Code::template_sites`]): the template object the record of the code holds
    /// for the site, made at its first evaluation, an argument of the tag's call
    /// (`#sec-tagged-templates-runtime-semantics-evaluation`).
    TemplateObject(u32),

    // ---- generators ------------------------------------------------------------------------
    /// `[] -> [v, tag]` across a suspension: the start of the code of a generator template
    /// after FunctionDeclarationInstantiation (`#sec-runtime-semantics-evaluategeneratorbody`):
    /// OrdinaryCreateFromConstructor of the running function with `%GeneratorPrototype%`
    /// (`#sec-ordinarycreatefromconstructor`), stored in local slot `s`, its [[GeneratorState]]
    /// suspended-start (GeneratorStart, `#sec-generatorstart`), then the frame suspends and the
    /// object is the value of the call. The resumption puts the received value and its tag on
    /// the stack; only `next`, [`TAG_NORMAL`], resumes a generator that has not started.
    GeneratorStart(u32),
    /// `[v] -> [r, tag]` across a suspension: Yield (`#sec-yield`) of `v` by the generator in
    /// local slot `s`: CreateIteratorResultObject(v, false) (`#sec-createiterresultobject`),
    /// then GeneratorYield (`#sec-generatoryield`): suspended-yield, and the frame suspends with
    /// the result as the value of the resumption. The resumption puts the received value `r`
    /// and its tag on the stack: [`TAG_NORMAL`] for `next`, [`TAG_THROW`] for `throw`,
    /// [`TAG_RETURN`] for `return`.
    Yield(u32),
    /// `[x1..xk, v] -> [x1..xn, v]` with `n` the operand: the value of a `return` given to a
    /// suspended generator at a `yield` inside an expression, above the statement-level entries:
    /// the entries of the expression around the `yield` are dropped, and the iterator of each
    /// array pattern among them whose [[Done]] is not set is closed with the return completion,
    /// innermost first (IteratorClose, `#sec-iteratorclose`, as the destructuring around the
    /// `yield` does with the abrupt completion of its element,
    /// `#sec-runtime-semantics-iteratordestructuringassignmentevaluation`). A throw of a close
    /// leaves every record on the stack, those closed marked done, for the handlers of the
    /// patterns.
    YieldReturn(u32),
    /// `[v] -> `: the return of a generator template, the generator in local slot `s`:
    /// [[GeneratorState]] completed, then CreateIteratorResultObject(v, true), which the frame
    /// returns (GeneratorStart, `#sec-generatorstart`, step 4).
    GeneratorReturn(u32),
    /// `[] -> []`: the generator in local slot `s` is completed: the block of the `finally`
    /// around the body of a generator template, which a throw leaving the body runs
    /// (GeneratorStart, step 4.g).
    GeneratorDone(u32),
    /// `[i, v, tag] -> [i, k, r]`, or `[v, k]` and a jump to `t`, after this one: a step of the
    /// loop of `yield*` (`#sec-generator-function-definitions-runtime-semantics-evaluation`,
    /// YieldExpression : `yield *` AssignmentExpression, step 8) on the Iterator Record `i`
    /// with the received completion, its value `v` and its tag: for [`TAG_NORMAL`] the call of
    /// [[NextMethod]] with `v`; for [`TAG_THROW`] the call of GetMethod(iterator, "throw")
    /// (`#sec-getmethod`) with `v`, or, when it is `undefined`, IteratorClose
    /// (`#sec-iteratorclose`) with a normal completion and a `TypeError`; for [`TAG_RETURN`]
    /// the call of GetMethod(iterator, "return") with `v`, or, when it is `undefined`, the jump
    /// with `v` and `k` [`TAG_RETURN`]. `r` is the result of the call and `k` the tag the
    /// `yield*` completes with once `r` is done: [`TAG_RETURN`] after a return completion,
    /// [`TAG_NORMAL`] otherwise. A generator object whose method is the one of
    /// `%GeneratorPrototype%` of any realm is resumed with no call: its frame runs above this
    /// one and hands `r` over as it suspends or returns (`docs/design/engine.md`, decision 3,
    /// "Suspended frames", item 6).
    DelegateStep(u32),
    /// `[i, k, r] -> [i, k, r]`, or `[v, k]` and a jump to `t`, after this one, when the inner
    /// result `r` is done: a `TypeError` when `r` is not an Object, then IteratorComplete(r)
    /// (`#sec-iteratorcomplete`); when it is true, `v` is IteratorValue(r)
    /// (`#sec-iteratorvalue`) and the record `i` is dropped. With `k` [`TAG_THROW`], which only
    /// [`Instruction::AsyncDelegateStep`] leaves, `r` is the awaited result of the `return` of
    /// AsyncIteratorClose (`#sec-asynciteratorclose`, steps 7 and 8) and nothing is read: a
    /// `TypeError` either way (step 8.b.iii.6).
    JumpIfDelegateDone(u32),
    /// `[i, k, r] -> [i, v, tag]` across a suspension: GeneratorYield(r) (`#sec-generatoryield`)
    /// by the generator in local slot `s` with the inner result `r` as it is, no new result
    /// object; the resumption puts the received value and its tag above the record, as at
    /// [`Instruction::Yield`].
    DelegateYield(u32),

    // ---- `async` functions ----------------------------------------------------------------
    /// `[] -> []`: the start of the code of an `async` template, before
    /// FunctionDeclarationInstantiation (`#sec-runtime-semantics-evaluateasyncfunctionbody`,
    /// step 1, NewPromiseCapability(`%Promise%`)): the promise of the call and its resolving
    /// functions, and the activation that holds them, stored in local slot `s`, its state
    /// executing (`docs/design/engine.md`, decision 3, "`async` functions on suspended frames",
    /// item 1). The code after it runs in a [`HandlerKind::Catch`] region whose block is
    /// [`Instruction::AsyncReject`].
    AsyncStart(u32),
    /// `[v] -> [r, tag]` across a suspension: Await(v) (`#sec-await`) by the activation in local
    /// slot `s`: PromiseResolve(`%Promise%`, v) (`#sec-promise-resolve`), the two built-in
    /// functions of the `await` and PerformPromiseThen of them (`#sec-performpromisethen`), then
    /// the activation suspended at a new suspension and the frame suspended into it, with the
    /// promise of the call as the value handed over. The resumption puts the received value `r`
    /// and its tag on the stack: [`TAG_NORMAL`] for a fulfilled promise, [`TAG_THROW`] for a
    /// rejected one, never [`TAG_RETURN`].
    Await(u32),
    /// `[v] -> `: the return of an `async` template, the activation in local slot `s`
    /// (AsyncBlockStart, `#sec-asyncblockstart`, steps 2.e and 2.f): the activation completed,
    /// the steps of the resolve function of the promise of the call with `v` (no call of it), and
    /// that promise returned by the frame.
    AsyncReturn(u32),
    /// `[e] -> `: a throw that leaves the body of an `async` template, the activation in local
    /// slot `s` (AsyncBlockStart, step 2.g, and EvaluateAsyncFunctionBody, step 3): the
    /// activation completed, the steps of the reject function of the promise of the call with
    /// `e` (no call of it), and that promise returned by the frame.
    AsyncReject(u32),

    // ---- async generators -----------------------------------------------------------------
    /// `[] -> [v, tag]` across a suspension: the start of the code of an async generator
    /// template after FunctionDeclarationInstantiation
    /// (`#sec-runtime-semantics-evaluateasyncgeneratorbody`): OrdinaryCreateFromConstructor of
    /// the running function with `%AsyncGeneratorPrototype%`
    /// (`#sec-ordinarycreatefromconstructor`), stored in local slot `s`, its queue empty and its
    /// [[AsyncGeneratorState]] suspended-start (AsyncGeneratorStart, `#sec-asyncgeneratorstart`),
    /// then the frame suspends and the object is the value of the call (`docs/design/engine.md`,
    /// decision 3, "Async generators on suspended frames", item 1). The resumption puts the
    /// received value and its tag on the stack; only `next`, [`TAG_NORMAL`], resumes an async
    /// generator that has not started. Its `await`s are [`Instruction::Await`] with slot `s`.
    AsyncGeneratorStart(u32),
    /// `[v] -> [r, tag]`, across a suspension or not: AsyncGeneratorYield
    /// (`#sec-asyncgeneratoryield`) of the awaited `v` by the async generator in local slot `s`:
    /// AsyncGeneratorCompleteStep (`#sec-asyncgeneratorcompletestep`) of the request at the head
    /// with `{ v, done: false }`; then, when its queue holds another request, the received
    /// completion of that request goes on the stack at once, with no suspension (step 9);
    /// otherwise suspended-yield, and the frame suspends. `r` and its tag: [`TAG_NORMAL`] for
    /// `next`, [`TAG_THROW`] for `throw`, [`TAG_RETURN`] for `return`, whose value the code
    /// then awaits (AsyncGeneratorUnwrapYieldResumption,
    /// `#sec-asyncgeneratorunwrapyieldresumption`).
    AsyncGeneratorYield(u32),
    /// `[v] -> `: the return of an async generator template, the async generator in local slot
    /// `s` (AsyncGeneratorStart, `#sec-asyncgeneratorstart`, step 4.f to 4.j for a normal or a
    /// return completion): draining-queue, AsyncGeneratorCompleteStep of the request at the head
    /// with `{ v, done: true }`, then AsyncGeneratorDrainQueue (`#sec-asyncgeneratordrainqueue`),
    /// and `undefined` returned by the frame.
    AsyncGeneratorReturn(u32),
    /// `[e] -> `: a throw that leaves the body of an async generator template, the async
    /// generator in local slot `s` (AsyncGeneratorStart, step 4.f to 4.j for a throw
    /// completion): draining-queue, the request at the head rejected with `e`, then
    /// AsyncGeneratorDrainQueue, and `undefined` returned by the frame.
    AsyncGeneratorReject(u32),
    /// `[i, v, tag] -> [i, k, r, x]`, or `[v, k]` and a jump to `t`, after this one: a step of
    /// the loop of `yield*` in an async generator
    /// (`#sec-generator-function-definitions-runtime-semantics-evaluation`, YieldExpression :
    /// `yield *` AssignmentExpression, step 8 with generatorKind async) on the Iterator Record
    /// `i` of GetIterator(value, async) with the received completion, as
    /// [`Instruction::DelegateStep`]: for [`TAG_NORMAL`] the call of [[NextMethod]] with `v`;
    /// for [`TAG_THROW`] the call of GetMethod(iterator, "throw") with `v`, or, when it is
    /// `undefined`, AsyncIteratorClose (`#sec-asynciteratorclose`) with a normal completion
    /// begun: the call of GetMethod(iterator, "return") with no argument, `r` its result and `k`
    /// [`TAG_THROW`], whose `await` and [`Instruction::JumpIfDelegateDone`] end the close with a
    /// `TypeError` (a `TypeError` at once when that method is `undefined` too); for
    /// [`TAG_RETURN`] the call of GetMethod(iterator, "return") with `v`, or, when it is
    /// `undefined`, the jump with `v` and `k` [`TAG_RETURN`] to the code that awaits `v` (step
    /// 8.c.iii). `r`, the result of the call, is awaited by the [`Instruction::Await`] after the
    /// [`Instruction::Pop`] of `x`, an `undefined` the call pushes. An async generator object
    /// whose method is the one of `%AsyncGeneratorPrototype%` of any realm is given the request
    /// with no call, as that builtin does: `r` is the promise of the request, and when the inner
    /// generator is resumed its frame runs above this one and hands `x` over as it leaves the
    /// frame stack (`docs/design/engine.md`, decision 3, "Async generators on suspended
    /// frames", item 6).
    AsyncDelegateStep(u32),
    /// `[i, k, r] -> [i, v, tag]`, across a suspension or not: IteratorValue(r)
    /// (`#sec-iteratorvalue`) of the awaited inner result `r` that is not done, then
    /// AsyncGeneratorYield of it by the async generator in local slot `s`
    /// (`#sec-asyncgeneratoryield`, as [`Instruction::AsyncGeneratorYield`], without an `await`
    /// of the value: step 8.a.vi); the resumption puts the received value and its tag above the
    /// record.
    AsyncDelegateYield(u32),
    /// `[] -> [m]`: ImportMeta (`#sec-meta-properties-runtime-semantics-evaluation`): the
    /// [[ImportMeta]] object of the running frame's module (GetActiveScriptOrModule), made at
    /// the first evaluation in that module through HostGetImportMetaProperties and
    /// HostFinalizeImportMeta and kept with the module. Module code only: the grammar admits
    /// `import.meta` nowhere else.
    ImportMeta,
    /// `[s] -> [p]`, or `[s, o] -> [p]` with `options`: EvaluateImportCall
    /// (`#sec-import-call-runtime-semantics-evaluation`, steps 7 to 14) of the specifier `s`
    /// and the options `o` (undefined without `options`), both evaluated before it: the
    /// promise of a new capability of %Promise%, rejected for every error of the specifier's
    /// ToString and of reading the options, or handed with the load to
    /// HostLoadImportedModule, whose referrer is the active script or module, or the current
    /// realm when none is.
    ImportCall {
        options: bool,
    },
    /// `[v] -> []`: the copy of Annex B.3.2.2 and B.3.2.3 for script and eval code
    /// (`#sec-web-compat-globaldeclarationinstantiation`,
    /// `#sec-web-compat-evaldeclarationinstantiation`), placed where the block-level function
    /// declaration `Code::annex_b[index]` is evaluated, with the value of its block binding
    /// loaded before it. It pops `v`. When bit `index` of the running frame's `annex_b` bits
    /// is on (the instantiation sets the bit of each declaration that got a `var` binding, and
    /// of no other), it stores `v` into the variable environment as
    /// `SetMutableBinding(F, v, false)` of the VariableEnvironment of the running execution
    /// context; with the bit off it does nothing else. It never looks `F` up from the block: a
    /// block, `catch` or `with` between the declaration and the variable environment does not
    /// see the store. A function's own code never has it: the compiler resolves the `var`
    /// binding statically and stores with `SetLocal` or `SetEnv`.
    AnnexBStore {
        index: u32,
    },
}

impl Instruction {
    /// The instruction index a jump names; `None` for an instruction that does not jump.
    pub fn target(&self) -> Option<u32> {
        match *self {
            Instruction::Jump(t)
            | Instruction::JumpIfTrue(t)
            | Instruction::JumpIfFalse(t)
            | Instruction::LoopJump(t)
            | Instruction::CaseJump(t)
            | Instruction::ForInNext(t)
            | Instruction::IteratorStep(t)
            | Instruction::AsyncIteratorStep(t)
            | Instruction::AsyncIteratorClose(t)
            | Instruction::DisposeAsyncNext(t)
            | Instruction::JumpIfTag { target: t, .. }
            | Instruction::DelegateStep(t)
            | Instruction::JumpIfDelegateDone(t)
            | Instruction::AsyncDelegateStep(t) => Some(t),
            Instruction::Undefined
            | Instruction::Null
            | Instruction::True
            | Instruction::False
            | Instruction::Number(_)
            | Instruction::BigInt(_)
            | Instruction::String(_)
            | Instruction::This
            | Instruction::NewTarget
            | Instruction::Closure(_)
            | Instruction::ArrowClosure(_)
            | Instruction::Pop
            | Instruction::Dup
            | Instruction::Dup2
            | Instruction::Bury(_)
            | Instruction::Nip(_)
            | Instruction::GetLocal(_)
            | Instruction::SetLocal(_)
            | Instruction::GetEnv { .. }
            | Instruction::SetEnv { .. }
            | Instruction::AssignImmutable(_)
            | Instruction::GetGlobal(_)
            | Instruction::ResolveGlobal(_)
            | Instruction::GetGlobalRef(_)
            | Instruction::PutGlobalRef(_)
            | Instruction::TypeofGlobal(_)
            | Instruction::DeleteGlobal(_)
            | Instruction::GetName(_)
            | Instruction::ResolveName(_)
            | Instruction::GetNameRef(_)
            | Instruction::PutNameRef(_)
            | Instruction::TypeofName(_)
            | Instruction::DeleteName(_)
            | Instruction::GetNameForCall(_)
            | Instruction::GetNamed(_)
            | Instruction::PutNamed(_)
            | Instruction::GetIndex
            | Instruction::PutIndex
            | Instruction::GetPrivate { .. }
            | Instruction::SetPrivate { .. }
            | Instruction::AddPrivateMethod { .. }
            | Instruction::NewPrivateName { .. }
            | Instruction::PropertyKey
            | Instruction::DeleteNamed(_)
            | Instruction::DeleteIndex
            | Instruction::SuperBase
            | Instruction::GetSuperNamed(_)
            | Instruction::GetSuperIndex
            | Instruction::PutSuperNamed(_)
            | Instruction::PutSuperIndex
            | Instruction::SuperKey
            | Instruction::DeleteSuper
            | Instruction::NewObject
            | Instruction::NewArray
            | Instruction::NewRegExp { .. }
            | Instruction::DefineField(_)
            | Instruction::AddPrivateField { .. }
            | Instruction::DefineGetter(_)
            | Instruction::DefineSetter(_)
            | Instruction::DefineMethod(_)
            | Instruction::InitProto
            | Instruction::ClassPrototype
            | Instruction::ClassHeritage
            | Instruction::MakeClassConstructor { .. }
            | Instruction::DefineClassMethod(_)
            | Instruction::DefineClassGetter(_)
            | Instruction::DefineClassSetter(_)
            | Instruction::DefineClassComputedMethod
            | Instruction::DefineClassComputedGetter
            | Instruction::DefineClassComputedSetter
            | Instruction::StoreInitializer(_)
            | Instruction::MakeMethod(_)
            | Instruction::InitInstance
            | Instruction::SetStrict(_)
            | Instruction::SetClassName
            | Instruction::DefineIndex(_)
            | Instruction::ArrayLength(_)
            | Instruction::Typeof
            | Instruction::ToNumber
            | Instruction::Negate
            | Instruction::BitNot
            | Instruction::Not
            | Instruction::ToNumeric
            | Instruction::Increment
            | Instruction::Decrement
            | Instruction::Mul
            | Instruction::Div
            | Instruction::Rem
            | Instruction::Exp
            | Instruction::Add
            | Instruction::Sub
            | Instruction::Shl
            | Instruction::Shr
            | Instruction::UShr
            | Instruction::Lt
            | Instruction::Gt
            | Instruction::LtEq
            | Instruction::GtEq
            | Instruction::InstanceOf
            | Instruction::In
            | Instruction::PrivateIn { .. }
            | Instruction::Eq
            | Instruction::NotEq
            | Instruction::StrictEq
            | Instruction::StrictNotEq
            | Instruction::BitAnd
            | Instruction::BitXor
            | Instruction::BitOr
            | Instruction::Call(_)
            | Instruction::CallEval(_)
            | Instruction::TailCall(_)
            | Instruction::TailCallEval(_)
            | Instruction::New(_)
            | Instruction::ForInStart
            | Instruction::GetIterator
            | Instruction::IteratorClose
            | Instruction::GetAsyncIterator
            | Instruction::AsyncIteratorNext
            | Instruction::AsyncIteratorClosed
            | Instruction::PushResources
            | Instruction::AddDisposable(_)
            | Instruction::DisposeResources
            | Instruction::DisposeAsyncBegin
            | Instruction::DisposeAsyncResume
            | Instruction::Throw
            | Instruction::ThrowSyntaxError(_)
            | Instruction::ThrowReferenceError(_)
            | Instruction::Return
            | Instruction::PushEnv(_)
            | Instruction::PushNamedEnv(_)
            | Instruction::PushWith
            | Instruction::PopEnv
            | Instruction::Tag(_)
            | Instruction::EndFinally
            | Instruction::LoadCompletion
            | Instruction::StoreCompletion
            | Instruction::Uninitialize(_)
            | Instruction::PushLexicalEnv(_)
            | Instruction::CopyEnv
            | Instruction::GetLocalChecked { .. }
            | Instruction::SetLocalChecked { .. }
            | Instruction::GetEnvChecked { .. }
            | Instruction::SetEnvChecked { .. }
            | Instruction::AssignConstLocal { .. }
            | Instruction::AssignConstEnv { .. }
            | Instruction::InitGlobal(_) => None,
            Instruction::ToString => None,
            Instruction::TemplateObject(_) => None,
            Instruction::GeneratorStart(_)
            | Instruction::Yield(_)
            | Instruction::YieldReturn(_)
            | Instruction::GeneratorReturn(_)
            | Instruction::GeneratorDone(_)
            | Instruction::DelegateYield(_) => None,
            Instruction::AsyncStart(_)
            | Instruction::Await(_)
            | Instruction::AsyncReturn(_)
            | Instruction::AsyncReject(_) => None,
            Instruction::AsyncGeneratorStart(_)
            | Instruction::AsyncGeneratorYield(_)
            | Instruction::AsyncGeneratorReturn(_)
            | Instruction::AsyncGeneratorReject(_)
            | Instruction::AsyncDelegateYield(_) => None,
            Instruction::ImportMeta
            | Instruction::ImportCall { .. }
            | Instruction::AnnexBStore { .. } => None,
            Instruction::Argument(_)
            | Instruction::RestArguments(_)
            | Instruction::PushVarEnv(_) => None,
            Instruction::RequireObjectCoercible | Instruction::PatternGet { .. } => None,
            Instruction::ToPropertyKey
            | Instruction::DefineComputedField
            | Instruction::DefineComputedGetter
            | Instruction::DefineComputedSetter
            | Instruction::DefineComputedMethod
            | Instruction::SetFunctionName
            | Instruction::CopyDataProperties
            | Instruction::PatternGetKey { .. }
            | Instruction::ObjectRest { .. } => None,
            Instruction::SpreadArray
            | Instruction::ArrayAppend
            | Instruction::ArrayGrow(_)
            | Instruction::CallSpread
            | Instruction::CallEvalSpread
            | Instruction::TailCallSpread
            | Instruction::TailCallEvalSpread
            | Instruction::NewSpread
            | Instruction::PatternStep(_)
            | Instruction::PatternSkip
            | Instruction::PatternRest(_) => None,
            Instruction::GetSuperConstructor
            | Instruction::SuperCall(_)
            | Instruction::SuperCallSpread
            | Instruction::SuperCallKept(_)
            | Instruction::BindThis(_)
            | Instruction::BindThisEnv { .. }
            | Instruction::BindThisName(_)
            | Instruction::KeepThis(_)
            | Instruction::KeepThisEnv { .. }
            | Instruction::UninitializeEnv { .. } => None,
            Instruction::JumpIfNotUndefined(t) | Instruction::JumpIfNullish(t) => Some(t),
        }
    }

    /// The same instruction with its jump target replaced; unchanged when it does not jump.
    pub(crate) fn with_target(self, t: u32) -> Instruction {
        match self {
            Instruction::Jump(_) => Instruction::Jump(t),
            Instruction::JumpIfTrue(_) => Instruction::JumpIfTrue(t),
            Instruction::JumpIfFalse(_) => Instruction::JumpIfFalse(t),
            Instruction::LoopJump(_) => Instruction::LoopJump(t),
            Instruction::CaseJump(_) => Instruction::CaseJump(t),
            Instruction::ForInNext(_) => Instruction::ForInNext(t),
            Instruction::IteratorStep(_) => Instruction::IteratorStep(t),
            Instruction::AsyncIteratorStep(_) => Instruction::AsyncIteratorStep(t),
            Instruction::AsyncIteratorClose(_) => Instruction::AsyncIteratorClose(t),
            Instruction::DisposeAsyncNext(_) => Instruction::DisposeAsyncNext(t),
            Instruction::JumpIfTag { tag, .. } => Instruction::JumpIfTag { tag, target: t },
            Instruction::JumpIfNotUndefined(_) => Instruction::JumpIfNotUndefined(t),
            Instruction::JumpIfNullish(_) => Instruction::JumpIfNullish(t),
            Instruction::DelegateStep(_) => Instruction::DelegateStep(t),
            Instruction::JumpIfDelegateDone(_) => Instruction::JumpIfDelegateDone(t),
            Instruction::AsyncDelegateStep(_) => Instruction::AsyncDelegateStep(t),
            other => other,
        }
    }
}

/// Whether a handler catches or runs a `finally` block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlerKind {
    /// The exception is pushed and the run continues at the target, the `catch` block.
    Catch,
    /// The throw completion record `[exception, TAG_THROW]` is pushed and the run continues at
    /// the target, the `finally` block.
    Finally,
    /// The handler of an array pattern, which an expression holds: the operand stack is dropped
    /// down to the topmost Iterator Record at `items` or above, the pattern's own, the one
    /// handler a temporary of an expression may stand under (the compiler counts the entries of
    /// statements alone); then as [`HandlerKind::Finally`]. Its target closes the record, drops
    /// it and throws again (`docs/design/engine.md`, decision 3, item 5 of "The iterator of
    /// `for`-`of`, of an array pattern and of a spread"). The loop of a `yield*` has one too,
    /// whose target drops its record without closing it and throws again.
    Pattern,
}

/// An entry of a handler table: a throw from an instruction `i` with `start <= i < end` continues
/// at `target` (an empty try block gives an empty range). Entries are in the order they are tried: an inner try statement's before an outer
/// one's, and of one statement the catch before the finally. A termination
/// (`Terminated(...)`) enters no handler (decision 3).
///
/// Before it continues at `target` the interpreter drops the operand stack down to `items`
/// entries and the environments down to `envs` [`Instruction::PushEnv`]s made in this frame,
/// the state of the frame at the try statement, and sets the frame's strictness to `strict`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler {
    pub kind: HandlerKind,
    pub start: u32,
    pub end: u32,
    pub target: u32,
    pub items: u32,
    pub envs: u32,
    /// Whether the code at `target` is strict mode code (`#sec-strict-mode-code`): the code's
    /// own strictness, or `true` inside the code of a class in non-strict code
    /// ([`Instruction::SetStrict`]). A throw from class code can reach a handler outside it,
    /// and one inside it can be entered from a frame resumed there.
    pub strict: bool,
}

/// The name of a slot of an environment the code makes ([`Instruction::PushNamedEnv`],
/// [`Instruction::PushLexicalEnv`], the record of eval code): a `strings` index, and whether the
/// binding is a `let` or `const` one, and `const`, and whether it is a name of the parameter of a
/// `catch` clause. Four bytes, as the index alone was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotName(u32);

impl SlotName {
    const LEXICAL: u32 = 1 << 31;
    const CONSTANT: u32 = 1 << 30;
    const CATCH: u32 = 1 << 29;
    const INDEX: u32 = SlotName::CATCH - 1;

    /// The slot name of a `var` binding or a `catch` parameter named `strings[name]`; `None`
    /// when the index needs the bits of the marks.
    pub fn plain(name: u32) -> Option<SlotName> {
        (name <= SlotName::INDEX).then_some(SlotName(name))
    }

    /// The slot name of a `let` binding, or with `constant` a `const` one.
    pub fn lexical(name: u32, constant: bool) -> Option<SlotName> {
        let marks = if constant {
            SlotName::LEXICAL | SlotName::CONSTANT
        } else {
            SlotName::LEXICAL
        };
        (name <= SlotName::INDEX).then_some(SlotName(name | marks))
    }

    /// The same name marked as bound by the parameter of a `catch` clause: the record that holds
    /// it is "the Environment Record for a Catch clause" that B.3.4 and EvalDeclarationInstantiation
    /// pass over, whatever the form of the parameter (a name, or a pattern whose names are `let`
    /// like).
    pub fn catch_parameter(self) -> SlotName {
        SlotName(self.0 | SlotName::CATCH)
    }

    /// Whether the name is bound by the parameter of a `catch` clause.
    pub fn is_catch_parameter(self) -> bool {
        self.0 & SlotName::CATCH != 0
    }

    /// The `strings` index of the name.
    pub fn name(self) -> u32 {
        self.0 & SlotName::INDEX
    }

    /// Whether the binding is a `let` or `const` one.
    pub fn is_lexical(self) -> bool {
        self.0 & SlotName::LEXICAL != 0
    }

    /// Whether the binding is a `const` one: immutable and strict.
    pub fn is_constant(self) -> bool {
        self.0 & SlotName::CONSTANT != 0
    }
}

/// A `let` or `const` name of the top level of a script or of eval code
/// ([`Code::lexical`]): its `strings` index, whether it is `const`, and, of eval code, where it
/// lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LexicalName {
    pub name: u32,
    pub constant: bool,
    /// `None` for a script, whose lexical names are bindings of the global environment's
    /// [[DeclarativeRecord]]; for eval code a local slot or a slot of its record.
    pub slot: Option<Slot>,
}

/// Where a parameter lives: a local slot of the frame, or a slot of the function environment
/// the call creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Local(u32),
    Env(u32),
}

/// The arguments object a call of a function makes (`#sec-functiondeclarationinstantiation`,
/// steps 15 to 22): only for a function whose own code references `arguments` and that has no
/// parameter and declares no function of that name (`docs/design/engine.md`, decision 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArgumentsObject {
    /// CreateMappedArgumentsObject (`#sec-createmappedargumentsobject`) for a non-strict
    /// function whose parameter list is simple: every parameter then has a slot of the function
    /// environment, which the object's parameter map reads and writes. Otherwise, in strict code
    /// or for a list that is not simple (`#sec-functiondeclarationinstantiation`, step 22),
    /// CreateUnmappedArgumentsObject (`#sec-createunmappedargumentsobject`).
    pub mapped: bool,
    /// The slot of the binding `arguments`, which the call initializes to the object.
    pub slot: Slot,
}

/// The template of an ECMAScript function (`#sec-ecmascript-function-objects`): what
/// OrdinaryFunctionCreate and the call need, and its code.
///
/// A call binds `this` (OrdinaryCallBindThis; an arrow function takes the `this` its
/// [`Instruction::ArrowClosure`] kept instead), makes a frame of `locals` slots and, when
/// `captured` is not empty or `eval_environment` is set, a function environment of
/// `captured.len()` slots named by `captured` whose outer is the function's [[Environment]];
/// it stores the arguments object in its slot
/// when the template asks for one, and the arguments in `params` in order (a later parameter of
/// the same name overwrites an earlier one, `#sec-functiondeclarationinstantiation`, step 22), a
/// missing one as `undefined`, and runs `instructions`, which begin with the instantiation of
/// the function declarations (step 36).
///
/// For a parameter list that is not simple (`binds_parameters`) the call stores no argument:
/// each slot of `params` starts uninitialized, the call keeps its arguments in the frame, in
/// the local slots after `locals`, and `instructions` begin with the binding of each parameter
/// in order ([`Instruction::Argument`], [`Instruction::RestArguments`]), then, when a parameter
/// has an initializer, the record of the body's `var` names ([`Instruction::PushVarEnv`]),
/// then the function declarations.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionTemplate {
    pub kind: FunctionKind,
    /// The value SetFunctionName gives: the declared name, the name NamedEvaluation gives an
    /// anonymous function (`#sec-runtime-semantics-namedevaluation`), `get <key>` or
    /// `set <key>` for an accessor, or empty.
    pub name: Vec<u16>,
    /// The `length` property: ExpectedArgumentCount
    /// (`#sec-static-semantics-expectedargumentcount`), the parameters before the first one with
    /// an initializer or the rest parameter.
    pub length: u32,
    pub strict: bool,
    /// A generator function (`function*`): its last local slot holds its generator object, its
    /// code starts the generator after FunctionDeclarationInstantiation
    /// ([`Instruction::GeneratorStart`]) and returns through [`Instruction::GeneratorReturn`].
    pub generator: bool,
    /// An `async` function or arrow function: its last local slot holds its activation, its
    /// code starts with [`Instruction::AsyncStart`], before the binding of its parameters, and
    /// returns through [`Instruction::AsyncReturn`] or, for a throw that leaves its body,
    /// [`Instruction::AsyncReject`]. It is no constructor and has no `prototype`
    /// (`#sec-runtime-semantics-instantiateasyncfunctionobject`). With `generator` set too, an
    /// async generator (`async function*`): its last local slot holds its async generator
    /// object, its code starts it after FunctionDeclarationInstantiation
    /// ([`Instruction::AsyncGeneratorStart`]) and ends through
    /// [`Instruction::AsyncGeneratorReturn`] or [`Instruction::AsyncGeneratorReject`]; it has a
    /// `prototype` and no [[Construct]]
    /// (`#sec-runtime-semantics-instantiateasyncgeneratorfunctionobject`).
    pub asynchronous: bool,
    /// Where each parameter goes, in order; for a parameter that is a pattern, where each name it
    /// binds goes, in source order (a list with a pattern is not simple: the call sets them
    /// uninitialized, [`FunctionTemplate::binds_parameters`]).
    pub params: Vec<Slot>,
    /// Whether the code binds the parameters, from the arguments the call keeps: a list that is
    /// not simple (`#sec-static-semantics-issimpleparameterlist`).
    pub binds_parameters: bool,
    /// Whether the function environment's outer is a record of its own, empty, which is the
    /// VariableEnvironment while the parameters are bound: non-strict code with an initializer
    /// that calls `eval` directly, whose `var` names go there, outside the parameters'
    /// environment (`#sec-functiondeclarationinstantiation`, steps 19 and 20).
    pub parameter_environment: bool,
    pub locals: u32,
    /// The names of the slots of the function environment, as `strings` indices. A lookup by
    /// name reads them.
    pub captured: Vec<u32>,
    /// The arguments object a call makes, if any.
    pub arguments: Option<ArgumentsObject>,
    /// The names of the slots of each environment [`Instruction::PushNamedEnv`] and
    /// [`Instruction::PushLexicalEnv`] make.
    pub scopes: Vec<Vec<SlotName>>,
    /// A named function expression whose own name is referenced: [`Instruction::Closure`] gives
    /// it the environment holding that name.
    pub self_binding: bool,
    /// Whether a call makes a function environment though `captured` is empty: an arrow
    /// function whose own non-strict code holds a direct `eval` call and that binds no name.
    /// The eval code adds its `var` and function names to the VariableEnvironment of its
    /// caller (`#sec-evaldeclarationinstantiation`), which must be the arrow's own and not the
    /// environment around it. Every other function with such a call has a binding (its
    /// arguments object at least), so `captured` is not empty and the flag is false.
    pub eval_environment: bool,
    pub instructions: Vec<Instruction>,
    /// The source position of each instruction.
    pub positions: Vec<Span>,
    pub handlers: Vec<Handler>,
    /// The span of the function's source text, in code units of the source the parser read:
    /// "the source text matched by" its FunctionDeclaration, FunctionExpression or
    /// MethodDefinition (`#sec-runtime-semantics-instantiateordinaryfunctionobject`,
    /// `#sec-runtime-semantics-definemethod`), from its first token (`function`; `get` or `set`
    /// of an accessor; the property name of a plain method) to its closing brace. An engine that
    /// keeps the source with the code reads the function's [[SourceText]] out of it
    /// (`#sec-function.prototype.tostring`).
    pub source_text: Span,
}

/// The compiled script: its own code and every function template in it.
///
/// ScriptEvaluation (`#sec-runtime-semantics-scriptevaluation`) runs
/// GlobalDeclarationInstantiation (`#sec-globaldeclarationinstantiation`) with `var_names` and
/// `function_declarations`, then `instructions` in a frame of `locals` slots with the global
/// environment as LexicalEnvironment; the script ends with the [`Instruction::Return`] of its
/// completion value. The code of a module ([`Code::module`]) runs with its module environment
/// as LexicalEnvironment and ends with the `Return` of `undefined`.
#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub strict: bool,
    pub instructions: Vec<Instruction>,
    pub positions: Vec<Span>,
    pub handlers: Vec<Handler>,
    pub locals: u32,
    /// The names of the slots of each environment [`Instruction::PushNamedEnv`] and
    /// [`Instruction::PushLexicalEnv`] make in the script's own code, and of the record of eval
    /// code ([`Code::eval_scope`]).
    pub scopes: Vec<Vec<SlotName>>,
    /// String constants as UTF-16 code units, each once.
    pub strings: Vec<Vec<u16>>,
    /// Number constants, each bit pattern once.
    pub numbers: Vec<f64>,
    /// BigInt constants, the value of each BigInt literal as its limbs, least significant first
    /// with no high zero limb (0n has none), each value once. A literal is never negative.
    pub bigints: Vec<Vec<u64>>,
    /// Every function of the script, numbered as the parser numbers them (in source order).
    pub functions: Vec<FunctionTemplate>,
    /// The `declaredVarNames` of GlobalDeclarationInstantiation, step 9: the names the script's
    /// `var` declarations bind that no function declaration of the script binds, in source order,
    /// as `strings` indices.
    pub var_names: Vec<u32>,
    /// The `functionsToInitialize` of GlobalDeclarationInstantiation, step 8: the last function
    /// declaration of each name, in source order, as `functions` indices.
    pub function_declarations: Vec<u32>,
    /// The LexicallyDeclaredNames of the top level, in source order: for a script the bindings
    /// GlobalDeclarationInstantiation checks (steps 3 and 4) and creates uninitialized (step 15);
    /// for eval code those of EvalDeclarationInstantiation (step 16), whose local slots start
    /// uninitialized.
    pub lexical: Vec<LexicalName>,
    /// Of eval code: the `scopes` entry that names the slots of the declarative record
    /// PerformEval makes for its lexical bindings (`#sec-performeval`, steps 17 to 19), when one
    /// of them lives there; `None` otherwise.
    pub eval_scope: Option<u32>,
    /// Of script and eval code: the block-level function declarations of the top code that
    /// B.3.2.2 and B.3.2.3 may give a `var` binding ([`AnnexBEntry`], one per declaration in
    /// source order, those of nested functions excluded); the index of an entry is the operand
    /// of the [`Instruction::AnnexBStore`] of its declaration and the number of its bit in the
    /// frame's `annex_b` bits. Empty for a module.
    pub annex_b: Vec<AnnexBEntry>,
    /// The site table: each tagged template of the code, its functions' included, numbered as
    /// the compile step reaches it ([`Instruction::TemplateObject`] names the number), with its
    /// template strings (`docs/design/engine.md`, decision 4, "Template objects", item 1).
    pub template_sites: Vec<TemplateSite>,
    /// Of a module: its environment's layout, its requests and entries, and the functions
    /// InitializeEnvironment instantiates ([`ModuleCode`]); `None` for a script and for eval
    /// code. A module's own `var_names`, `function_declarations` and `lexical` are empty.
    pub module: Option<ModuleCode>,
    /// The bytes the compile step's ledger charged for the code's vectors, by capacity, and
    /// still holds: the vectors above, the inner ones and those of every template. The owner of
    /// the code takes them over (the engine's script record owns them) or credits them when it
    /// drops the code.
    pub charged: usize,
}

/// A block-level function declaration of script or eval code that may get a `var` binding
/// ([`Code::annex_b`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnnexBEntry {
    /// The declaration's function, as a [`Code::functions`] index.
    pub function: u32,
    /// Its name F, as a [`Code::strings`] index.
    pub name: u32,
}

/// The kind of a slot of a module environment ([`ModuleCode::slots`]), which says how
/// InitializeEnvironment makes it (`#sec-source-text-module-record-initialize-environment`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleSlot {
    /// An import binding of a name (step 7.c, `#sec-createimportbinding`): immutable, and filled
    /// with the binding ResolveExport answers, through which every read goes.
    Import,
    /// An import of a module's namespace (step 7.b): immutable, initialized to the namespace
    /// object.
    NamespaceImport,
    /// A `var` name (step 21): initialized to `undefined`.
    Var,
    /// A function declaration of the top level (step 24.b.iii): initialized to the function
    /// InitializeEnvironment instantiates ([`ModuleCode::function_declarations`]).
    Function,
    /// A `let` name: uninitialized until its declaration.
    Let,
    /// A `const` name: immutable, uninitialized until its declaration.
    Const,
    /// A class declaration's name: uninitialized until the class is defined.
    Class,
    /// `*default*`: of `export default` of an expression or of a nameless class, uninitialized
    /// until the body stores the value; of a nameless function declaration, instantiated as a
    /// [`ModuleSlot::Function`] is (`#sec-exports-runtime-semantics-evaluation`).
    Default,
}

/// A ModuleRequest Record (`#sec-modulerequest-record`): the specifier and the attributes, each
/// key and value a `strings` index, sorted by key as the tree has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRequest {
    pub specifier: u32,
    pub attributes: Vec<(u32, u32)>,
}

/// The [[ImportName]] of an ImportEntry or of an indirect ExportEntry: a name, as a `strings`
/// index, or the module's namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleImportName {
    Name(u32),
    Namespace,
}

/// An ImportEntry Record (`#sec-importentry-record`) with the slot it fills: its request as an
/// index into [`ModuleCode::requests`], the name it imports, and the slot of its local name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportBinding {
    pub request: u32,
    pub import_name: ModuleImportName,
    pub slot: u32,
}

/// A local ExportEntry Record (`#sec-exportentry-record`, no [[ModuleRequest]]): the exported
/// name, a `strings` index, and the slot of its local name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalExport {
    pub export_name: u32,
    pub slot: u32,
}

/// An indirect ExportEntry Record: the exported name, the request, and the name of the other
/// module it re-exports (or that module's namespace, `export * as ns from`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndirectExport {
    pub export_name: u32,
    pub request: u32,
    pub import_name: ModuleImportName,
}

/// A function InitializeEnvironment instantiates (step 24.b.iii): its `functions` index and
/// the slot it initializes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleFunction {
    pub function: u32,
    pub slot: u32,
}

/// The module part of a [`Code`] (`docs/design/engine.md`, "Module records", item 3): what
/// InitializeEnvironment and the module record read beside the body's code.
///
/// The module environment is a declarative record with one slot per entry of
/// `scopes[scope]`, which names its slots as [`Instruction::PushNamedEnv`]'s table does (a `let`,
/// `const`, class, import or `*default*` slot marked lexical, the immutable ones `const`); the
/// import bindings come first, in the order of the ImportEntries, then the `var` names, then the
/// lexically declared names of the top level, each group in source order (the order of steps 7,
/// 21 and 24 of `#sec-source-text-module-record-initialize-environment`). The body runs with it
/// as LexicalEnvironment, in a frame of [`Code::locals`] slots, and every top-level name of the
/// module is one of its slots: the code reads and writes them with the instructions of a slot
/// of a named environment (`GetEnv`, `GetEnvChecked`, `SetEnv`, `AssignConstEnv`), never the
/// global object.
#[derive(Clone, Debug, PartialEq)]
pub struct ModuleCode {
    /// The `scopes` entry that names the module environment's slots.
    pub scope: u32,
    /// The kind of each slot, in slot order.
    pub slots: Vec<ModuleSlot>,
    /// [[RequestedModules]]: each ModuleRequest once, in source order of its first request.
    pub requests: Vec<ModuleRequest>,
    /// [[ImportEntries]] in source order, each with the slot it fills.
    pub imports: Vec<ImportBinding>,
    /// [[LocalExportEntries]] in source order.
    pub local_exports: Vec<LocalExport>,
    /// [[IndirectExportEntries]] in source order.
    pub indirect_exports: Vec<IndirectExport>,
    /// [[StarExportEntries]] in source order: the request of each `export * from`.
    pub star_exports: Vec<u32>,
    /// The functions InitializeEnvironment instantiates, in source order: the function
    /// declarations of the top level, a nameless `export default function` among them.
    pub function_declarations: Vec<ModuleFunction>,
    /// [[HasTLA]]: `Some` with the local slot of the body's activation when the module has
    /// top-level `await` (`story:top-level-await`), the local slot after those of its code; `None`
    /// for a module without one.
    pub async_slot: Option<u32>,
}

impl ModuleCode {
    /// The bytes the module part's vectors own, by capacity.
    pub fn capacity_bytes(&self) -> usize {
        let requests = self.requests.iter().fold(buffer(&self.requests), |sum, r| {
            sum.saturating_add(buffer(&r.attributes))
        });
        [
            buffer(&self.slots),
            requests,
            buffer(&self.imports),
            buffer(&self.local_exports),
            buffer(&self.indirect_exports),
            buffer(&self.star_exports),
            buffer(&self.function_declarations),
        ]
        .iter()
        .fold(0usize, |sum, bytes| sum.saturating_add(*bytes))
    }
}

/// A tagged template site of a [`Code`]: per template string in source order its TV as a
/// `strings` index, `None` where it is undefined (a NotEscapeSequence), and its TRV as a
/// `strings` index (`#sec-static-semantics-templatestrings`).
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateSite {
    pub cooked: Vec<Option<u32>>,
    pub raw: Vec<u32>,
}

/// The bytes of a vector's buffer by its capacity.
fn buffer<T>(v: &Vec<T>) -> usize {
    v.capacity().saturating_mul(size_of::<T>())
}

/// The bytes of the names tables of `scopes` by capacity.
fn scopes_bytes(scopes: &Vec<Vec<SlotName>>) -> usize {
    scopes.iter().fold(buffer(scopes), |sum, names| {
        sum.saturating_add(buffer(names))
    })
}

impl FunctionTemplate {
    /// The bytes the template's vectors own, by capacity.
    pub fn capacity_bytes(&self) -> usize {
        [
            buffer(&self.name),
            buffer(&self.params),
            buffer(&self.captured),
            scopes_bytes(&self.scopes),
            buffer(&self.instructions),
            buffer(&self.positions),
            buffer(&self.handlers),
        ]
        .iter()
        .fold(0usize, |sum, bytes| sum.saturating_add(*bytes))
    }
}

impl Code {
    /// The bytes the code's vectors own, by capacity: its own, the constants' and every
    /// template's. What [`Code::charged`] holds for code from a charged entry.
    pub fn capacity_bytes(&self) -> usize {
        let strings = self.strings.iter().fold(buffer(&self.strings), |sum, s| {
            sum.saturating_add(buffer(s))
        });
        let functions = self
            .functions
            .iter()
            .fold(buffer(&self.functions), |sum, f| {
                sum.saturating_add(f.capacity_bytes())
            });
        let bigints = self.bigints.iter().fold(buffer(&self.bigints), |sum, b| {
            sum.saturating_add(buffer(b))
        });
        [
            buffer(&self.instructions),
            buffer(&self.positions),
            buffer(&self.handlers),
            scopes_bytes(&self.scopes),
            strings,
            buffer(&self.numbers),
            bigints,
            functions,
            buffer(&self.var_names),
            buffer(&self.function_declarations),
            buffer(&self.lexical),
            buffer(&self.annex_b),
            self.template_sites
                .iter()
                .fold(buffer(&self.template_sites), |sum, site| {
                    sum.saturating_add(buffer(&site.cooked))
                        .saturating_add(buffer(&site.raw))
                }),
            self.module.as_ref().map_or(0, ModuleCode::capacity_bytes),
        ]
        .iter()
        .fold(0usize, |sum, bytes| sum.saturating_add(*bytes))
    }
}

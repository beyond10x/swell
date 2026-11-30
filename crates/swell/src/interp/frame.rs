//! A frame of the engine's frame stack (`docs/design/engine.md`, decision 3: instruction index,
//! operand stack, local slots, environment, handler table; ECMA-262 9.4,
//! `#sec-execution-contexts`). Filled by `story:interpreter-and-script-entry-points`.
//!
//! A frame is an ECMAScript code execution context: of a script or of eval code (its Function is
//! null) or of a call of an ECMAScript function. It holds the code it runs (the script's
//! [`Compiled`] and, for a function, the index of its template), the instruction index, the
//! operand stack, the local slots, the LexicalEnvironment (`None` for the global environment of
//! the frame's realm) with the number of environments it made itself (`PushEnv`,
//! `PushNamedEnv`, `PushLexicalEnv`, `PushWith`), the VariableEnvironment, the `this`
//! value, the function, the realm, the script, and for a script the completion value register.
//!
//! What a frame takes beyond its fixed part (its locals and its operand stack as it grows) is
//! charged to the memory budget and credited when the frame is popped; so are the key list a
//! `for`-`in` enumerator on its operand stack holds and the box of a `for`-`of` Iterator
//! Record there, each credited earlier when its entry leaves the stack.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

use swell_compiler::bytecode::{Handler, Instruction};

use crate::env::NameReference;
use crate::heap::PrivateNameRef;
use crate::heap::accounting::ChargedVec;
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::module::ScriptOrModule;
use crate::object::property::Key;
use crate::ops::disposal::trace_resources;
use crate::ops::iteration::IteratorRecord;
use crate::script::Compiled;
use crate::value::{ObjectRef, Value};

use super::using::DisposalScope;

/// An entry of the operand stack: a language value, or one of the five engine entries of the
/// bytecode (`swell_compiler::bytecode`, "Values on the operand stack").
pub(crate) enum Entry {
    Value(Value),
    /// The Reference Record of a global name (`ResolveGlobal`), or of a name looked up at run
    /// time (`ResolveName`) that is unresolvable or that the global environment binds: whether
    /// it is resolvable, its [[Base]] then being the global environment.
    Reference(bool),
    /// The Reference Record of a name looked up at run time (`ResolveName`) whose [[Base]] is
    /// this declarative record.
    DeclarativeReference(Handle),
    /// The Reference Record of a name looked up at run time whose [[Base]] is the Object
    /// Environment Record of a `with` statement with this binding object.
    ObjectReference(ObjectRef),
    /// The enumerator of a for-in statement (`ForInStart`).
    Enumerator(Box<Enumerator>),
    /// The Iterator Record of a for-of statement (`GetIterator`), boxed so the entry stays as
    /// large as it was (`interp/for_of.rs`).
    Iterator(Box<IteratorRecord>),
    /// The resource list of a scope that holds `using` declarations (`PushResources`), boxed
    /// so the entry stays as large as it was (`interp/using.rs`).
    Resources(Box<DisposalScope>),
    /// The tag of a completion record (`Tag`).
    Tag(u32),
}

impl Entry {
    /// The entry of the Reference Record `reference`.
    pub(crate) fn of_name(reference: NameReference) -> Entry {
        match reference {
            NameReference::Unresolvable => Entry::Reference(false),
            NameReference::Global => Entry::Reference(true),
            NameReference::Declarative(env) => Entry::DeclarativeReference(env),
            NameReference::Object(object) => Entry::ObjectReference(object),
        }
    }

    /// The Reference Record of a name the entry holds, if it holds one.
    pub(crate) fn name_reference(&self) -> Option<NameReference> {
        match *self {
            Entry::Reference(false) => Some(NameReference::Unresolvable),
            Entry::Reference(true) => Some(NameReference::Global),
            Entry::DeclarativeReference(env) => Some(NameReference::Declarative(env)),
            Entry::ObjectReference(object) => Some(NameReference::Object(object)),
            Entry::Value(_)
            | Entry::Enumerator(_)
            | Entry::Iterator(_)
            | Entry::Resources(_)
            | Entry::Tag(_) => None,
        }
    }
}

/// What a local slot or a slot of a declarative record holds: a value, or the uninitialized
/// state of a `let` or `const` binding before its declaration ran (`docs/design/engine.md`,
/// decision 3, "Lexical bindings", item 2). A type of the engine that no host interface and no
/// builtin receives; the same size as a [`Value`], so a slot costs what it cost before. A slot of
/// a private record holds a Private Name (`docs/design/engine.md`, "Private names", item 1),
/// which is no value: read where a value is expected it is a logic error of the engine
/// (section 13), which faults the agent.
///
/// A slot of a module environment that an import binding names holds the binding it is bound
/// to (`#sec-createimportbinding`, an indirect binding): a slot of another module's
/// environment, [`ImportTarget`], read through at every access
/// (`story:module-linking-and-evaluation`; `Agent::through_import` of `env/mod.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SlotValue {
    Value(Value),
    Uninitialized,
    PrivateName(PrivateNameRef),
    Import(ImportTarget),
}

/// The target of an import binding: slot `slot` of the environment record whose handle, without
/// the agent's key, is `index` and `generation` (the key is put back from the heap, as
/// `ScriptOrModule` puts it back), so that a slot stays as large as a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImportTarget {
    index: u32,
    generation: u32,
    pub(crate) slot: u32,
}

impl ImportTarget {
    /// The target slot `slot` of the environment `env`.
    pub(crate) fn new(env: Handle, slot: u32) -> ImportTarget {
        ImportTarget {
            index: env.index,
            generation: env.generation,
            slot,
        }
    }

    /// The target environment's handle in the heap of `key`.
    pub(crate) fn environment(self, key: u32) -> Handle {
        Handle {
            key,
            index: self.index,
            generation: self.generation,
        }
    }
}

impl SlotValue {
    /// The value, when the slot holds one.
    pub(crate) fn value(self) -> Option<Value> {
        match self {
            SlotValue::Value(value) => Some(value),
            SlotValue::Uninitialized | SlotValue::PrivateName(_) | SlotValue::Import(_) => None,
        }
    }

    /// Report what the slot holds to the collector: a value's handle, a Private Name, or the
    /// environment an import binding reads through.
    pub(crate) fn trace(self, mark: &mut Mark) {
        match self {
            SlotValue::Value(value) => mark.value(value),
            SlotValue::PrivateName(name) => mark.push(Item::PrivateName(name.handle)),
            // The module record that owns the target environment reaches it too (the
            // importer's environment marks its module, whose [[LoadedModules]] mark the
            // target module, whose `LinkState::environment` marks the environment), but a slot
            // that holds a handle marks it: no handle is held unmarked on the strength of
            // another path, which a later change could cut.
            SlotValue::Import(target) => {
                let key = mark.key();
                mark.push(Item::Environment(target.environment(key)));
            }
            SlotValue::Uninitialized => {}
        }
    }
}

/// The state of a for-in statement's enumeration: the object and its keys as
/// EnumerateObjectProperties (`#sec-enumerate-object-properties`) gave them, and the next one.
/// `object` is `None` for the empty enumerator of `undefined` and `null`. `bytes` is what the
/// list of keys was charged (0 for the empty enumerator): it is part of the frame's `charged`
/// while the enumerator is on the operand stack, and credited when it leaves it
/// (`Agent::truncate_stack`) or with the frame. `chain` is the chain of objects the walk went
/// through when it met a Proxy, which the loop reads instead of asking [[GetPrototypeOf]] again
/// (each object of the chain is asked for its prototype once, by the walk), traced with the
/// enumerator; its charge is its own and is credited when it drops, with the entry or with the
/// frame (a generator's frame with the generator). Empty for a chain without a Proxy.
pub(crate) struct Enumerator {
    pub(crate) object: Option<ObjectRef>,
    pub(crate) keys: Vec<Key>,
    pub(crate) next: usize,
    pub(crate) bytes: u64,
    pub(crate) chain: ChargedVec<ObjectRef>,
}

/// The Annex B bits of a frame (`Frame::annex_b`): bit `i` of `words` (word `i / 64`, bit
/// `i % 64`) is set when `Code::annex_b[i]` got a `var` binding. A struct of its own, so that a
/// frame holds the 8 bytes of a pointer to it and not the 24 of a vector.
pub(crate) struct AnnexBBits {
    pub(crate) words: Vec<u64>,
}

/// One ECMAScript code execution context.
pub(crate) struct Frame {
    /// The code of the script the frame runs code of.
    pub(crate) compiled: Rc<Compiled>,
    /// The template of the function the frame runs; `None` for the script's own code.
    pub(crate) template: Option<u32>,
    /// The index of the next instruction.
    pub(crate) pc: usize,
    pub(crate) stack: Vec<Entry>,
    /// The local slots of the code; for a call of a function whose parameter list is not
    /// simple the arguments follow them, kept for the code that binds the parameters
    /// (`interp/parameters.rs`).
    pub(crate) locals: Vec<SlotValue>,
    /// The LexicalEnvironment: a record of the `environments` arena, or `None` for the global
    /// environment of `realm`.
    pub(crate) env: Option<Handle>,
    /// The VariableEnvironment, where a direct `eval` of non-strict code adds its `var` and
    /// function bindings (`#sec-performeval`, `#sec-evaldeclarationinstantiation`): `None` for
    /// the global environment of `realm` (a script), the record the call made for a function
    /// (one whose code contains a direct `eval` always makes one, `swell-compiler`'s
    /// `resolve.rs`; while the parameters of non-strict code with an initializer that calls
    /// `eval` directly are bound, the empty record outside it, and from `PushVarEnv` on the
    /// record of the body's `var` names), and the caller's, or the record of its own for strict
    /// eval code, for eval code.
    pub(crate) var_env: Option<Handle>,
    /// How many of the environments on the way out from `env` this frame made (`PushEnv`,
    /// `PushNamedEnv`, `PushLexicalEnv`, `PushVarEnv` and `PushWith`).
    pub(crate) pushed_envs: u32,
    /// The `this` binding (ResolveThisBinding, `#sec-resolvethisbinding`).
    pub(crate) this: Value,
    /// The function GetThisEnvironment answers (`#sec-getthisenvironment`, [[FunctionObject]]):
    /// the callee; for an arrow function the function its box kept, that of the code that made
    /// it (`docs/design/engine.md`, decision 3, "`this` and `arguments` in an arrow function",
    /// item 4); for direct eval code the caller frame's (item 5); `None` for a script, an
    /// indirect eval's code and an arrow made outside function code.
    pub(crate) function: Option<ObjectRef>,
    /// [[NewTarget]] (`#sec-function-environment-records`, GetNewTarget `#sec-getnewtarget`):
    /// the NewTarget of a [[Construct]], set before the code runs and never changed; for an
    /// arrow function the value its box kept, for direct eval code the caller frame's; `None`
    /// (`undefined`) for every other frame.
    pub(crate) new_target: Option<ObjectRef>,
    /// The Realm component.
    pub(crate) realm: Handle,
    /// The ScriptOrModule component.
    pub(crate) script: ScriptOrModule,
    /// Whether the code is strict mode code.
    pub(crate) strict: bool,
    /// The completion value register of a script.
    pub(crate) completion: Value,
    /// Which [[Construct]] the frame runs, if any ("Classes", item 8, `docs/design/engine.md`),
    /// which decides what its return answers ([`Constructed`]).
    pub(crate) constructed: Constructed,
    /// The bytes charged for the frame, the key lists of the enumerators and the Iterator
    /// Records on its operand stack, credited when it is popped.
    pub(crate) charged: u64,
    /// The Annex B.3.2.2 and B.3.2.3 bits of script and eval code: bit `i` is set when the
    /// block-level function declaration `Code::annex_b[i]` got a `var` binding, which its
    /// `AnnexBStore { index: i }` then stores to (`Agent::enable_annex_b`); empty, and no bit
    /// set, for every other frame. Boxed so that the field takes the eight bytes of a pointer in
    /// every frame, `None` until `enable_annex_b` sets the first bit: the box and its words are
    /// charged to the frame (`charged`) when they are made and when they grow.
    pub(crate) annex_b: Option<Box<AnnexBBits>>,
}

/// Which [[Construct]] a frame runs (`#sec-ecmascript-function-objects-construct-argumentslist-newtarget`;
/// `docs/design/engine.md`, "Classes", item 8), as large as an `Option<ObjectRef>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Constructed {
    /// A call, eval code or a script: the return answers its value.
    None,
    /// The [[Construct]] of a base constructor, with the `this` object made for it: a return
    /// with no object answers that object (step 10).
    Base(ObjectRef),
    /// The [[Construct]] of a derived constructor, which made no object: its `this` is the
    /// binding of its code, which `KeepThis` copies into the frame's `this` before a return;
    /// the return answers by steps 10 to 12 (`Agent::derived_result`).
    Derived,
}

/// The bytes a frame charges besides its locals and its operand stack.
pub(crate) fn frame_bytes() -> u64 {
    u64::try_from(size_of::<Frame>()).unwrap_or(u64::MAX)
}

/// The bytes one operand stack entry takes.
pub(crate) fn entry_bytes() -> u64 {
    u64::try_from(size_of::<Entry>()).unwrap_or(u64::MAX)
}

impl Frame {
    /// The instructions the frame runs.
    pub(crate) fn instructions(&self) -> &[Instruction] {
        match self.template {
            None => &self.compiled.code.instructions,
            Some(index) => self
                .compiled
                .code
                .functions
                .get(usize::try_from(index).unwrap_or(usize::MAX))
                .map_or(&[], |template| template.instructions.as_slice()),
        }
    }

    /// The handler table of the code the frame runs.
    pub(crate) fn handlers(&self) -> &[Handler] {
        match self.template {
            None => &self.compiled.code.handlers,
            Some(index) => self
                .compiled
                .code
                .functions
                .get(usize::try_from(index).unwrap_or(usize::MAX))
                .map_or(&[], |template| template.handlers.as_slice()),
        }
    }

    /// What the frame holds, for the root site of `interp/mod.rs`: the operand stack, the
    /// locals, the environment, `this`, the function, the realm, the script (which holds the
    /// constants of the code), the completion value and the constructed object.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        for entry in &self.stack {
            match entry {
                Entry::Value(value) => mark.value(*value),
                Entry::Enumerator(enumerator) => {
                    if let Some(object) = enumerator.object {
                        mark.object(object);
                    }
                    for key in &enumerator.keys {
                        key.trace(mark);
                    }
                    for &object in &enumerator.chain {
                        mark.object(object);
                    }
                }
                Entry::Iterator(record) => {
                    mark.object(record.iterator);
                    mark.value(record.next_method);
                }
                Entry::Resources(scope) => {
                    trace_resources(&scope.resources, mark);
                    if let Some(progress) = &scope.progress {
                        progress.trace(mark);
                    }
                }
                Entry::DeclarativeReference(env) => mark.push(Item::Environment(*env)),
                Entry::ObjectReference(object) => mark.object(*object),
                Entry::Reference(_) | Entry::Tag(_) => {}
            }
        }
        for slot in &self.locals {
            slot.trace(mark);
        }
        if let Some(env) = self.env {
            mark.push(Item::Environment(env));
        }
        if let Some(env) = self.var_env {
            mark.push(Item::Environment(env));
        }
        mark.value(self.this);
        if let Some(function) = self.function {
            mark.object(function);
        }
        if let Some(new_target) = self.new_target {
            mark.object(new_target);
        }
        mark.push(Item::Realm(self.realm));
        self.script.trace(mark);
        mark.value(self.completion);
        if let Constructed::Base(object) = self.constructed {
            mark.object(object);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SlotValue;
    use crate::value::Value;

    /// Decision 3, "Lexical bindings", item 2: the uninitialized state takes no room of its own,
    /// so a local slot and a record's slot are charged as a `Value` was.
    #[test]
    fn a_slot_is_as_large_as_a_value() {
        assert_eq!(size_of::<SlotValue>(), size_of::<Value>());
        assert_eq!(size_of::<SlotValue>(), 16);
    }

    /// "Classes", item 8: the three states of a frame's `constructed` (no [[Construct]], the
    /// object of a base constructor, a derived constructor) take the room of an
    /// `Option<ObjectRef>`, so `frame_bytes()` does not grow.
    #[test]
    fn constructed_is_as_large_as_an_option_of_an_object() {
        use super::Constructed;
        use crate::value::ObjectRef;
        assert_eq!(size_of::<Constructed>(), size_of::<Option<ObjectRef>>());
    }

    /// `AnnexBStore` (B.3.2.2, B.3.2.3) of the one block function of `{ function g() {} }`, run in
    /// a script frame by hand: with the frame's bit clear it stores nothing, with it set
    /// (`Agent::enable_annex_b`) it stores into the frame's VariableEnvironment: a property of
    /// the global object when `var_env` is `None`, a binding of the record otherwise. The bits
    /// grow by words, the growth charged to the frame.
    #[test]
    fn annex_b_store_writes_the_variable_environment_only_when_its_bit_is_set() {
        use super::{Constructed, Frame};
        use crate::env::{Bound, NameReference};
        use crate::heap::arena::Handle;
        use crate::host::agent::Agent;
        use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
        use crate::module::ScriptOrModule;
        use crate::{Parsed, Source};
        use alloc::vec;

        // The record is made inside, after the last safe point before the frame holds it: a
        // collection at every safe point frees a record nothing holds.
        fn run(
            agent: &mut Agent<NoHooks>,
            script: Handle,
            record: bool,
            set: bool,
        ) -> Option<Handle> {
            let var_env = record.then(|| agent.new_environment(None, 0, None).unwrap());
            let (realm, compiled) = agent.script_parts(script).unwrap();
            let count = usize::try_from(compiled.code.locals).unwrap();
            let strict = compiled.code.strict;
            let frame = Frame {
                compiled,
                template: None,
                pc: 0,
                stack: vec![],
                locals: vec![SlotValue::Value(Value::Undefined); count],
                env: None,
                var_env,
                pushed_envs: 0,
                this: Value::Undefined,
                function: None,
                new_target: None,
                realm,
                script: ScriptOrModule::script(script),
                strict,
                completion: Value::Undefined,
                constructed: Constructed::None,
                charged: 0,
                annex_b: None,
            };
            let entered = agent.enter_code(None).unwrap();
            let result = agent.run_frame(
                frame,
                |agent| {
                    if set { agent.enable_annex_b(0) } else { Ok(()) }
                },
            );
            agent.leave_code(entered);
            assert!(result.is_ok(), "the script did not complete: {result:?}");
            var_env
        }

        let (mut agent, realm) = agent_with_realm();
        let source = "{ function g() { return 7; } }";
        let script = match agent.parse_script(&realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(script)) => script,
            other => panic!("{source:?} did not parse: {other:?}"),
        };
        enter(&mut agent, &realm);
        let handle = agent.heap.roots.get_script(&script.0).unwrap();
        let (realm_handle, compiled) = agent.script_parts(handle).unwrap();
        assert_eq!(compiled.code.annex_b.len(), 1);
        let key = compiled.keys[compiled.code.annex_b[0].name as usize];
        let global = agent.global_binding_object(realm_handle).unwrap();

        run(&mut agent, handle, false, false);
        assert!(!agent.has_property(global, key).unwrap());
        let record = run(&mut agent, handle, true, false).unwrap();
        assert!(agent.bound(record, key).unwrap().is_none());

        let record = run(&mut agent, handle, true, true).unwrap();
        assert!(matches!(
            agent.bound(record, key).unwrap(),
            Some(Bound::Added(_))
        ));
        let stored = agent
            .name_value(NameReference::Declarative(record), realm_handle, key, false)
            .unwrap();
        assert!(matches!(stored, Some(Value::Object(_))), "{stored:?}");
        assert!(!agent.has_property(global, key).unwrap());

        run(&mut agent, handle, false, true);
        assert!(agent.has_property(global, key).unwrap());
        assert!(matches!(agent.get(global, key), Ok(Value::Object(_))));
    }

    /// `Agent::enable_annex_b` charges what it makes: the vector's header when the frame's box
    /// is made (`None` until then, so a frame without a bit has no cost beyond its pointer) and
    /// eight bytes for each word the bits grow by, to the heap accounting and to the frame's
    /// `charged`; a growth the budget does not leave room for (one byte short) is refused with
    /// nothing charged and nothing grown; `pop_frame` credits it all.
    #[test]
    fn enable_annex_b_charges_the_box_and_the_words_and_pop_frame_credits_them() {
        use super::{Constructed, Frame};
        use crate::host::hooks::test_host::{agent_with_realm, enter};
        use crate::module::ScriptOrModule;
        use crate::{Parsed, Source};
        use alloc::vec;

        let (mut agent, realm) = agent_with_realm();
        let source = "{ function g() {} }";
        let script = match agent.parse_script(&realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(script)) => script,
            other => panic!("{source:?} did not parse: {other:?}"),
        };
        enter(&mut agent, &realm);
        let handle = agent.heap.roots.get_script(&script.0).unwrap();
        let (realm_handle, compiled) = agent.script_parts(handle).unwrap();
        let frame = Frame {
            compiled,
            template: None,
            pc: 0,
            stack: vec![],
            locals: vec![],
            env: None,
            var_env: None,
            pushed_envs: 0,
            this: Value::Undefined,
            function: None,
            new_target: None,
            realm: realm_handle,
            script: ScriptOrModule::script(handle),
            strict: false,
            completion: Value::Undefined,
            constructed: Constructed::None,
            charged: 0,
            annex_b: None,
        };
        agent.push_frame(frame);
        let before = agent.heap.accounting.used();
        let header = u64::try_from(size_of::<super::AnnexBBits>()).unwrap();
        assert!(agent.top_frame().unwrap().annex_b.is_none());

        // Bit 70 is in the second word: the box and two words.
        agent.enable_annex_b(70).unwrap();
        assert_eq!(agent.heap.accounting.used() - before, header + 16);
        assert_eq!(agent.top_frame().unwrap().charged, header + 16);

        // A bit of a word that exists costs nothing.
        agent.enable_annex_b(1).unwrap();
        assert_eq!(agent.heap.accounting.used() - before, header + 16);
        let top = agent.top_frame().unwrap();
        assert_eq!(
            top.annex_b.as_ref().map(|bits| bits.words.as_slice()),
            Some(&[2, 1 << 6][..])
        );

        // Bit 130 is in the third word: eight bytes more.
        agent.enable_annex_b(130).unwrap();
        assert_eq!(agent.heap.accounting.used() - before, header + 24);
        assert_eq!(agent.top_frame().unwrap().charged, header + 24);

        // The fourth word with a limit one byte short: refused, nothing charged, nothing grown.
        let used = agent.heap.accounting.used();
        agent.heap.accounting.set_limit(used + 7);
        assert!(agent.enable_annex_b(200).is_err());
        assert_eq!(agent.heap.accounting.used(), used);
        let top = agent.top_frame().unwrap();
        assert_eq!(top.charged, header + 24);
        assert_eq!(top.annex_b.as_ref().map(|bits| bits.words.len()), Some(3));

        agent.pop_frame().unwrap();
        assert_eq!(agent.heap.accounting.used(), before);
    }
}

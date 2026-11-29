//! Module namespace exotic objects (ECMA-262 10.4.6, `#sec-module-namespace-exotic-objects`;
//! GetModuleNamespace, `#sec-getmodulenamespace`; ModuleNamespaceCreate,
//! `#sec-modulenamespacecreate`): `import * as ns`, `export * as ns from`, the eleven internal
//! methods of a namespace, its [[Exports]] in the order of code units, and the steps it spends.
//! Written by `story:module-namespace-objects`. Run also with the feature
//! `collect-every-safe-point`.
//!
//! The host of these tests finishes every load inside the hook, with a module it parses from
//! its table of sources (one module per specifier, kept for the agent's life, so that a second
//! graph that names a specifier reaches the same module).
#![cfg(test)]

use crate::support;

use std::rc::Rc;

use support::host::{limits, seeds};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, HookCx, HostData, HostDefined, Limits, LoadRequest, Module, ModuleRef, ModuleStatus,
    Outcome, Parsed, PromiseState, Realm, RealmRef, Root, Source, Tracer, Value,
};

/// The state of the host of these tests.
#[derive(Default)]
struct Graph {
    /// The source of each specifier.
    sources: Vec<(String, String)>,
    /// The [[HostDefined]] the hook gives the module of a specifier, when it has one.
    defined: Vec<(String, HostDefined)>,
    /// The realm the hook parses in.
    realm: Option<RealmRef>,
    /// The modules the hook parsed, by specifier.
    parsed: Vec<(String, ModuleRef)>,
}

/// Finish `request` inside the hook with the module of its specifier: the one parsed before,
/// or a new one from the table of sources.
fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16(request.specifier()).unwrap();
    let state = cx.host_mut().state_mut::<Graph>();
    let known = state
        .parsed
        .iter()
        .find(|(name, _)| *name == specifier)
        .map(|(_, module)| *module);
    let module = match known {
        Some(module) => module,
        None => {
            let source = state
                .sources
                .iter()
                .find(|(name, _)| *name == specifier)
                .map(|(_, source)| source.clone())
                .unwrap_or_else(|| panic!("no source for {specifier}"));
            let defined = state
                .defined
                .iter()
                .find(|(name, _)| *name == specifier)
                .map(|(_, defined)| Rc::clone(defined));
            let realm = state.realm.unwrap();
            let parsed = cx.parse_module(realm, Source::Utf8(&source), defined);
            let Ok(Parsed::Parsed(module)) = parsed else {
                panic!("{specifier} did not parse: {parsed:?}");
            };
            let state = cx.host_mut().state_mut::<Graph>();
            state.parsed.push((specifier, module));
            module
        }
    };
    let finished = cx.finish_loading_imported_module(request, Ok(module));
    assert!(finished.is_ok(), "{finished:?}");
}

const HOOKS: Hooks = Hooks {
    host_load_imported_module,
    ..Hooks::PROVIDED
};

/// A [[HostDefined]] that holds nothing: the tests count the references to it.
struct Tag;

impl HostData for Tag {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// An agent of the host of these tests with `limits`, a realm, and the table `sources`.
fn agent_with(limits: Limits, sources: &[(&str, &str)]) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(Scripted::new(Graph::default(), HOOKS), limits, seeds()).unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let realm_ref = agent.with_cx(&realm, |cx| cx.realm_ref(&realm)).unwrap();
    let state = agent.host_mut().state_mut::<Graph>();
    state.realm = Some(realm_ref.unwrap());
    state.sources = sources
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    (agent, realm)
}

/// What `root` holds, for a message: the kind and the message of an error, or the value.
fn shown(agent: &mut Agent<Scripted>, realm: &Realm, root: &Root) -> String {
    agent
        .with_cx(realm, |cx| {
            let value = cx.get(root).unwrap();
            match cx.error_summary(value).unwrap() {
                Some(summary) => format!(
                    "{:?}: {}",
                    summary.kind,
                    String::from_utf16_lossy(&summary.message.unwrap_or_default())
                ),
                None => format!("{value:?}"),
            }
        })
        .unwrap()
}

/// `parse_module` of `source`, which must parse, with `defined` as its [[HostDefined]].
fn module(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    source: &str,
    defined: Option<HostDefined>,
) -> Module {
    match agent
        .parse_module(realm, Source::Utf8(source), defined)
        .unwrap()
    {
        Parsed::Parsed(module) => module,
        Parsed::Errors(errors) => {
            let shown: Vec<String> = errors
                .iter()
                .map(|error| shown(agent, realm, error))
                .collect();
            panic!("{source:?} did not parse: {shown:?}")
        }
        Parsed::Terminated(termination) => panic!("{source:?} answered {termination:?}"),
    }
}

/// The graph of the first module `source`, loaded (its promise must be fulfilled).
fn loaded(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> Module {
    let root = module(agent, realm, source, None);
    load(agent, realm, &root);
    root
}

/// Load the graph of `root`; its promise must be fulfilled.
fn load(agent: &mut Agent<Scripted>, realm: &Realm, root: &Module) {
    let graph = match agent.load_requested_modules(root, None).unwrap() {
        Outcome::Normal(graph) => graph,
        other => panic!("load_requested_modules answered {other:?}"),
    };
    match agent.promise_state(&graph).unwrap() {
        PromiseState::Fulfilled(_) => {}
        PromiseState::Rejected(error) => {
            panic!("the load rejected: {}", shown(agent, realm, &error))
        }
        PromiseState::Pending => panic!("the load is pending"),
    }
}

/// Link and evaluate `root`, loaded: `link` must answer `Normal(())`, and the promise of the
/// evaluation is fulfilled, or the error it was rejected with.
fn link_and_evaluate(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    root: &Module,
) -> Result<(), String> {
    match agent.link(root).unwrap() {
        Outcome::Normal(()) => {}
        Outcome::Throw(error) => return Err(format!("link threw {}", shown(agent, realm, &error))),
        Outcome::Terminated(termination) => return Err(format!("link ended in {termination:?}")),
    }
    let promise = match agent.evaluate_module(root).unwrap() {
        Outcome::Normal(promise) => promise,
        other => return Err(format!("evaluate_module answered {other:?}")),
    };
    match agent.promise_state(&promise).unwrap() {
        PromiseState::Fulfilled(_) => Ok(()),
        PromiseState::Rejected(error) => Err(format!("rejected: {}", shown(agent, realm, &error))),
        PromiseState::Pending => Err("pending".to_string()),
    }
}

/// The text of the String the script `source` evaluates to, or what it answered instead.
fn read(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> String {
    let script = match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{source:?} answered {other:?}"),
    };
    match agent.evaluate_script(&script).unwrap() {
        Outcome::Normal(root) => agent
            .with_cx(realm, |cx| match cx.get(&root).unwrap() {
                Value::String(string) => cx.to_rust_string_lossy(string).unwrap(),
                other => format!("{other:?}"),
            })
            .unwrap(),
        Outcome::Throw(error) => format!("threw {}", shown(agent, realm, &error)),
        Outcome::Terminated(termination) => format!("{termination:?}"),
    }
}

/// The global `out` that the first module `source` of the graph of `sources` sets: the graph
/// is loaded, linked and evaluated in a new agent.
fn out_of(sources: &[(&str, &str)], source: &str) -> String {
    let (mut agent, realm) = agent_with(limits(), sources);
    let root = loaded(&mut agent, &realm, source);
    if let Err(failed) = link_and_evaluate(&mut agent, &realm, &root) {
        return failed;
    }
    read(&mut agent, &realm, "String(globalThis.out)")
}

/// [[Exports]] is sorted by code units (`#sec-modulenamespacecreate`, step 6), and
/// [[OwnPropertyKeys]] answers it, then the Symbol `%Symbol.toStringTag%`
/// (`#sec-module-namespace-exotic-objects-ownpropertykeys`). Two of the names are ordered one
/// way by code units and the other way by code points: U+1F600 is the pair 0xD83D 0xDE00,
/// before U+FF61, while its code point is after. `"10"` comes before `"9"`, `"B"` before
/// `"a"`. A name two star exports answer with different bindings (`shared`) is ambiguous and
/// left out, and so is the `default` of a module a star export reaches
/// (`#sec-getmodulenamespace`, step 3.c); the module's own `default` stays.
#[test]
fn a_namespace_lists_its_exports_in_code_unit_order() {
    let sources = [
        (
            "./a.js",
            r#"let v = 0;
               export { v as "\u{FF61}", v as "\u{1F600}", v as b, v as B, v as "10", v as "9", v as a };
               export default 1;
               export * from './b.js';
               export * from './c.js';"#,
        ),
        ("./b.js", "export let shared = 1, onlyB = 2;"),
        (
            "./c.js",
            "export let shared = 3, onlyC = 4; export default 5;",
        ),
    ];
    let out = out_of(
        &sources,
        "import * as ns from './a.js';
         let names = [];
         for (let name in ns) names.push(name);
         globalThis.out = [
           Reflect.ownKeys(ns).map(String).join(),
           Object.keys(ns).join(),
           names.join(),
           'shared' in ns,
           String(ns.shared),
         ].join(' ');",
    );
    let names = "10,9,B,a,b,default,onlyB,onlyC,\u{1F600},\u{FF61}";
    assert_eq!(
        out,
        format!("{names},Symbol(Symbol.toStringTag) {names} {names} false undefined")
    );
}

/// [[GetPrototypeOf]] is null, [[SetPrototypeOf]] is SetImmutablePrototype, [[IsExtensible]]
/// false and [[PreventExtensions]] true (10.4.6.1 to 10.4.6.4); [[GetOwnProperty]] answers an
/// export as a writable, enumerable, non-configurable data property and `%Symbol.toStringTag%`
/// as `"Module"`, neither writable, enumerable nor configurable (10.4.6.5, 28.3.1);
/// [[DefineOwnProperty]] follows the draft's steps (10.4.6.6), [[HasProperty]] answers the
/// exports and the Symbol (10.4.6.7).
#[test]
fn a_namespace_is_not_extensible_and_has_a_null_prototype() {
    let out = out_of(
        &[("./a.js", "export let x = 1; export function f() {}")],
        "import * as ns from './a.js';
         const d = Object.getOwnPropertyDescriptor(ns, 'x');
         const t = Object.getOwnPropertyDescriptor(ns, Symbol.toStringTag);
         globalThis.out = [
           Object.getPrototypeOf(ns) === null,
           Object.isExtensible(ns),
           Reflect.preventExtensions(ns),
           Object.isExtensible(ns),
           Reflect.setPrototypeOf(ns, null),
           Reflect.setPrototypeOf(ns, {}),
           Object.getPrototypeOf(ns) === null,
           Object.isSealed(ns),
           Object.isFrozen(ns),
           d.value, d.writable, d.enumerable, d.configurable,
           t.value, t.writable, t.enumerable, t.configurable,
           Object.getOwnPropertyDescriptor(ns, 'y') === undefined,
           Reflect.defineProperty(ns, 'x', { value: 1 }),
           Reflect.defineProperty(ns, 'x', { value: 1, writable: true, enumerable: true }),
           Reflect.defineProperty(ns, 'x', { value: 2 }),
           Reflect.defineProperty(ns, 'x', { writable: false }),
           Reflect.defineProperty(ns, 'x', { enumerable: false }),
           Reflect.defineProperty(ns, 'x', { configurable: true }),
           Reflect.defineProperty(ns, 'x', { get() {} }),
           Reflect.defineProperty(ns, 'y', { value: 1 }),
           Reflect.defineProperty(ns, Symbol.toStringTag, { value: 'Module' }),
           Reflect.defineProperty(ns, Symbol.toStringTag, { value: 'other' }),
           Reflect.defineProperty(ns, Symbol.iterator, { value: 1 }),
           Object.prototype.toString.call(ns),
           ns[Symbol.toStringTag],
           Reflect.has(ns, Symbol.toStringTag),
           Reflect.has(ns, Symbol.iterator),
           Reflect.has(ns, 'x'),
           Reflect.has(ns, 'y'),
           typeof ns.f,
         ].join();",
    );
    assert_eq!(
        out,
        "true,false,true,false,true,false,true,true,false,\
         1,true,true,false,Module,false,false,false,true,\
         true,true,false,false,false,false,false,false,true,false,false,\
         [object Module],Module,true,false,true,false,function"
    );
}

/// [[Get]] of an export whose binding is not initialized throws a `ReferenceError`
/// (`#sec-module-namespace-exotic-objects-get-p-receiver`, step 12, GetBindingValue), and so
/// does [[GetOwnProperty]], which reads it (`Object.keys`); [[HasProperty]], [[Delete]] and
/// [[OwnPropertyKeys]] read no binding. A module that imports its own namespace reads it
/// before and after its `let`.
#[test]
fn a_namespace_read_of_an_uninitialized_binding_throws_a_reference_error() {
    let out = out_of(
        &[(
            "./a.js",
            "import * as self from './a.js';
             let seen = [];
             const name = (f) => { try { f(); return 'read'; } catch (e) { return e.constructor.name; } };
             seen.push(name(() => self.x));
             seen.push(name(() => Object.keys(self)));
             seen.push(name(() => Object.getOwnPropertyDescriptor(self, 'x')));
             seen.push('x' in self);
             seen.push(Reflect.deleteProperty(self, 'x'));
             seen.push(Reflect.ownKeys(self).length);
             export let x = 1;
             seen.push(self.x);
             globalThis.out = seen.join();",
        )],
        "import './a.js';",
    );
    assert_eq!(
        out,
        "ReferenceError,ReferenceError,ReferenceError,true,false,2,1"
    );
}

/// [[Set]] answers false (10.4.6.9), for an export with its own value too, and [[Delete]]
/// false for an export, true for another String (10.4.6.10); a Symbol takes the ordinary
/// method. In module code, which is strict, an assignment to an export and a `delete` of one
/// throw a `TypeError`. The export stays a live binding of its module.
#[test]
fn set_and_delete_of_an_export_answer_false() {
    let out = out_of(
        &[(
            "./a.js",
            "export let x = 1; export function bump() { x++; }",
        )],
        "import * as ns from './a.js';
         const out = [
           Reflect.set(ns, 'x', 2),
           Reflect.set(ns, 'x', ns.x),
           Reflect.set(ns, 'y', 2),
           Reflect.set(ns, Symbol.iterator, 2),
           ns.x,
           Reflect.deleteProperty(ns, 'x'),
           Reflect.deleteProperty(ns, 'y'),
           Reflect.deleteProperty(ns, Symbol.toStringTag),
           Reflect.deleteProperty(ns, Symbol.iterator),
         ];
         try { ns.x = 3; out.push('assigned'); } catch (e) { out.push(e.constructor.name); }
         try { delete ns.x; out.push('deleted'); } catch (e) { out.push(e.constructor.name); }
         ns.bump();
         out.push(ns.x);
         globalThis.out = out.join();",
    );
    assert_eq!(
        out,
        "false,false,false,false,1,false,true,false,true,TypeError,TypeError,2"
    );
}

/// `export * as ns from` re-exports the namespace of its module (`#sec-resolveexport`, the
/// binding name NAMESPACE): read through a named import, through `default` (`export * as
/// default`), through the namespace of the re-exporting module, and by `import * as` of the
/// module itself, one object (InitializeEnvironment, steps 7.b and 7.c.iii). The import is
/// immutable.
#[test]
fn export_star_as_re_exports_the_namespace() {
    let out = out_of(
        &[
            ("./a.js", "export let x = 1;"),
            (
                "./b.js",
                "export * as inner from './a.js'; export * as default from './a.js';",
            ),
        ],
        "import * as a from './a.js';
         import * as b from './b.js';
         import { inner } from './b.js';
         import d, { default as named } from './b.js';
         const out = [
           inner === a, b.inner === a, d === a, named === a, b.default === a,
           Object.keys(b).join('|'), inner.x,
         ];
         try { inner = 1; out.push('assigned'); } catch (e) { out.push(e.constructor.name); }
         globalThis.out = out.join();",
    );
    assert_eq!(out, "true,true,true,true,true,default|inner,1,TypeError");
}

/// A string export name (`arbitrary-module-namespace-names`) is a key of the namespace: one
/// with a space, the empty String, and `"0"`, an array index, which a member expression with
/// the Number 0 reads too. A namespace in the prototype chain of an Array refuses the Array's
/// fast store of an index it exports (`object/array.rs`): its [[Set]] answers false.
#[test]
fn a_string_export_name_is_a_key_of_the_namespace() {
    let out = out_of(
        &[(
            "./a.js",
            r#"let v = 'v'; export { v as "a b", v as "0", v as "", v as x };"#,
        )],
        r#"import * as ns from './a.js';
           import { "a b" as y, "0" as z } from './a.js';
           const array = [];
           Object.setPrototypeOf(array, ns);
           globalThis.out = [
             JSON.stringify(Object.keys(ns)), ns["a b"], ns[0], ns["0"], ns[""],
             0 in ns, '1' in ns, y, z, Object.getOwnPropertyDescriptor(ns, 0).value,
             Reflect.set(array, 0, 1), array.length, Object.hasOwn(array, 0), array[0],
           ].join();"#,
    );
    assert_eq!(
        out,
        r#"["","0","a b","x"],v,v,v,v,true,false,v,v,v,false,0,false,v"#
    );
}

/// GetModuleNamespace makes one object per module and keeps it in the module
/// (`#sec-getmodulenamespace`, step 3.d): two `import * as` of a module, the namespace a
/// second module imports and re-exports by `export { n }`, and that of a later graph of the
/// same agent that imports the module again, are one object; another module's is another.
#[test]
fn get_module_namespace_makes_one_object_per_module() {
    let sources = [
        ("./a.js", "export let x = 1;"),
        (
            "./b.js",
            "import * as n from './a.js'; export { n }; export const self = n;",
        ),
    ];
    let (mut agent, realm) = agent_with(limits(), &sources);
    let first = loaded(
        &mut agent,
        &realm,
        "import * as n1 from './a.js';
         import * as n2 from './a.js';
         import * as b from './b.js';
         import { n } from './b.js';
         globalThis.first = n1;
         globalThis.out = [n1 === n2, n1 === n, n1 === b.n, n1 === b.self, b !== n1].join();",
    );
    assert_eq!(link_and_evaluate(&mut agent, &realm, &first), Ok(()));
    assert_eq!(
        read(&mut agent, &realm, "globalThis.out"),
        "true,true,true,true,true"
    );
    let second = loaded(
        &mut agent,
        &realm,
        "import * as again from './a.js'; globalThis.out = String(again === globalThis.first);",
    );
    assert_eq!(link_and_evaluate(&mut agent, &realm, &second), Ok(()));
    assert_eq!(read(&mut agent, &realm, "globalThis.out"), "true");
}

/// The namespace keeps its module alive (its trace reports [[Module]]): after the host drops
/// the root of the graph's first module, that module's record goes (its [[HostDefined]] is
/// dropped), while the module of the namespace a global keeps stays and its export reads after
/// collections. Every export of that module comes through `export *`, so no resolution of
/// [[Exports]] names it and only [[Module]] reaches it. Once the global is deleted, the module
/// goes too.
#[test]
fn a_namespace_keeps_its_module_alive() {
    let (mut agent, realm) = agent_with(
        limits(),
        &[
            ("./a.js", "export * from './b.js';"),
            ("./b.js", "export let x = 'alive';"),
        ],
    );
    let root_tag: HostDefined = Rc::new(Tag);
    let a_tag: HostDefined = Rc::new(Tag);
    agent
        .host_mut()
        .state_mut::<Graph>()
        .defined
        .push(("./a.js".to_string(), Rc::clone(&a_tag)));
    let root = module(
        &mut agent,
        &realm,
        "import * as ns from './a.js'; globalThis.kept = ns;",
        Some(Rc::clone(&root_tag)),
    );
    load(&mut agent, &realm, &root);
    assert_eq!(link_and_evaluate(&mut agent, &realm, &root), Ok(()));
    drop(root);
    let state = agent.host_mut().state_mut::<Graph>();
    state.parsed.clear();
    state.defined.clear();
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    assert_eq!(Rc::strong_count(&root_tag), 1, "the first module is freed");
    assert_eq!(
        Rc::strong_count(&a_tag),
        2,
        "the namespace keeps its module"
    );
    assert_eq!(
        read(&mut agent, &realm, "kept.x + ' ' + Object.keys(kept)"),
        "alive x"
    );
    read(&mut agent, &realm, "delete globalThis.kept; ''");
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    assert_eq!(
        Rc::strong_count(&a_tag),
        1,
        "the module goes with its namespace"
    );
}

/// A source of `count` exports `e0` to `e<count - 1>`.
fn exports(count: usize) -> String {
    (0..count)
        .map(|i| format!("export let e{i} = {i};\n"))
        .collect()
}

/// The steps of `link` of the first module `source` over the module `./a.js` of `a`, and what
/// it answered, in a new agent with `steps` per entry.
fn link_steps(a: &str, source: &str, steps: u64) -> (u64, String, ModuleStatus) {
    let (mut agent, realm) = agent_with(
        Limits {
            steps_per_entry: steps,
            ..limits()
        },
        &[("./a.js", a)],
    );
    let root = loaded(&mut agent, &realm, source);
    let answer = match agent.link(&root).unwrap() {
        Outcome::Normal(()) => "Normal".to_string(),
        Outcome::Throw(error) => format!("Throw {}", shown(&mut agent, &realm, &error)),
        Outcome::Terminated(termination) => format!("{termination:?}"),
    };
    let status = agent.module_status(&root).unwrap();
    (agent.last_entry_steps().unwrap(), answer, status)
}

/// The steps a binary search spends to find `name` in `names`, sorted: one per name it
/// compares (the namespace's lookup, `object/module_namespace.rs`).
fn probes(names: &[String], name: &str) -> u64 {
    let (mut low, mut high, mut probes) = (0, names.len(), 0);
    while low < high {
        probes += 1;
        let middle = (low + high) / 2;
        match names[middle].as_str().cmp(name) {
            std::cmp::Ordering::Equal => break,
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
        }
    }
    probes
}

/// Steps (`docs/design/engine.md`, "The step budget"). GetModuleNamespace of a module of k
/// exports spends, in `link`, one step for the module GetExportedNames visits, one per
/// ResolveExport (k names of one module, no scan past `SMALL` for k = 5), and the sort k
/// steps before each of its ceil(log2 k) passes; the namespace import adds one slot to the
/// first module's environment: 1 + 5 + 3 * 5 + 1 = 22 steps more than a link of `import
/// './a.js'`. A lookup of a name in [[Exports]] spends one step per name it compares, a binary
/// search: a read of `e150` in a namespace of 300 exports spends that many more than in a
/// namespace of that one export. A namespace of 300 exports links at its steps and, with one
/// step less per entry, ends in `StepBudget` and leaves the first module `Unlinked`.
#[test]
fn a_namespace_of_many_exports_ends_in_step_budget() {
    let five = exports(5);
    let (plain, answer, _) = link_steps(&five, "import './a.js';", 1_000_000);
    assert_eq!(answer, "Normal");
    let (with, answer, _) = link_steps(&five, "import * as ns from './a.js';", 1_000_000);
    assert_eq!(answer, "Normal");
    assert_eq!(with - plain, 1 + 5 + 3 * 5 + 1);

    let many = exports(300);
    let source = "import * as ns from './a.js';";
    let (steps, answer, status) = link_steps(&many, source, 10_000_000);
    assert_eq!((answer.as_str(), status), ("Normal", ModuleStatus::Linked));
    let (_, answer, status) = link_steps(&many, source, steps - 1);
    assert_eq!(
        (answer.as_str(), status),
        ("StepBudget", ModuleStatus::Unlinked)
    );
    let (_, answer, status) = link_steps(&many, source, steps);
    assert_eq!((answer.as_str(), status), ("Normal", ModuleStatus::Linked));

    let (mut agent, realm) = agent_with(
        Limits {
            steps_per_entry: 10_000_000,
            ..limits()
        },
        &[("./big.js", &many), ("./one.js", "export let e150 = 150;")],
    );
    let root = loaded(
        &mut agent,
        &realm,
        "import * as big from './big.js'; import * as one from './one.js';
         globalThis.big = big; globalThis.one = one;",
    );
    assert_eq!(link_and_evaluate(&mut agent, &realm, &root), Ok(()));
    let mut read_steps = |source: &str| {
        assert_eq!(read(&mut agent, &realm, source), "150");
        agent.last_entry_steps().unwrap()
    };
    let in_one = read_steps("String(one.e150)");
    let in_big = read_steps("String(big.e150)");
    let mut names: Vec<String> = (0..300).map(|i| format!("e{i}")).collect();
    names.sort();
    assert_eq!(in_big - in_one, probes(&names, "e150") - 1);
}

/// A namespace in the prototype chain of an ordinary object (`o = Object.create(ns)`): the
/// walks of OrdinaryGet, OrdinaryHasProperty and OrdinarySet hand over to its own methods
/// (`object/ordinary.rs`, `walk_hands_over_to`): `o.x` reads the export through the chain,
/// `"x" in o` is true, and `Reflect.set(o, "x", 1)` answers false and leaves `o` with no own
/// `x`, the namespace's [[Set]] refusing; so for a name it does not export.
#[test]
fn a_namespace_in_a_prototype_chain_reads_and_refuses() {
    let out = out_of(
        &[("./a.js", "export let x = 'x';")],
        "import * as ns from './a.js';
         const o = Object.create(ns);
         globalThis.out = [
           o.x, 'x' in o, 'y' in o, String(o.y), o[Symbol.toStringTag],
           Reflect.set(o, 'x', 1), Object.hasOwn(o, 'x'), o.x,
           Reflect.set(o, 'y', 1), Object.hasOwn(o, 'y'),
         ].join();",
    );
    assert_eq!(
        out,
        "x,true,false,undefined,Module,false,false,x,false,false"
    );
}

/// The JavaScript helper of the cases below: what `f` answers as a String, or the name of
/// the constructor of what it throws.
const TRY_JS: &str = "const t = (f) => { try { return String(f()); } catch (err) { return err.constructor.name; } };";

/// Each internal method through the doors of `Object`, `Reflect` and the operators.
#[test]
fn every_door_of_the_internal_methods() {
    let root = format!(
        "import * as ns from './a.js'; import * as e from './e.js'; import * as s from './s.js';
         {TRY_JS}
         globalThis.out = [
           t(() => Reflect.getPrototypeOf(ns) === null),
           t(() => ns.__proto__),
           t(() => '__proto__' in ns),
           t(() => Object.setPrototypeOf(ns, {{}}) === ns),
           t(() => Object.setPrototypeOf(ns, null) === ns),
           t(() => Object.setPrototypeOf(ns, Object.prototype) === ns),
           t(() => Reflect.isExtensible(ns)),
           t(() => Object.preventExtensions(ns) === ns),
           t(() => Object.freeze(ns) === ns),
           t(() => Object.isFrozen(ns)),
           t(() => Object.seal(ns) === ns),
           t(() => Object.isSealed(ns)),
           t(() => Object.freeze(e) === e),
           t(() => Object.isFrozen(e)),
           t(() => Object.isSealed(e)),
           t(() => Object.defineProperty(ns, 'x', {{ value: 2 }}) === ns),
           t(() => Object.defineProperty(ns, 'x', {{ value: 1 }}) === ns),
           t(() => Reflect.defineProperty(ns, 'x', {{ value: 1, writable: true, enumerable: true, configurable: false }})),
           t(() => Reflect.defineProperty(ns, 'x', {{}})),
           t(() => Reflect.defineProperty(ns, 'x', {{ set(v) {{}} }})),
           t(() => Reflect.defineProperty(ns, 'x', {{ value: 1, writable: false }})),
           t(() => Reflect.defineProperty(ns, Symbol.toStringTag, {{ value: 'Module', writable: false, enumerable: false, configurable: false }})),
           t(() => Reflect.defineProperty(ns, Symbol.toStringTag, {{ configurable: true }})),
           t(() => Reflect.get(ns, 'x', {{ x: 9 }})),
           t(() => Reflect.get(ns, Symbol.toStringTag, {{}})),
           t(() => ns['y']),
           t(() => Reflect.set(ns, Symbol.toStringTag, 'a')),
           t(() => {{ ns.y = 1; }}),
           t(() => {{ ns[Symbol.iterator] = 1; }}),
           t(() => delete ns.y),
           t(() => delete ns[Symbol.iterator]),
           t(() => {{ delete ns[Symbol.toStringTag]; }}),
           t(() => Object.getOwnPropertyNames(ns).join('|')),
           t(() => Object.getOwnPropertySymbols(ns)[0] === Symbol.toStringTag),
           t(() => Object.entries(ns).join('|')),
           t(() => Object.values(ns).join('|')),
           t(() => JSON.stringify(ns)),
           t(() => JSON.stringify(Object.assign({{}}, ns))),
           t(() => JSON.stringify({{ ...ns }})),
           t(() => Object.getOwnPropertyDescriptors(ns).x.writable),
           t(() => Object.prototype.hasOwnProperty.call(ns, 'x')),
           t(() => Object.prototype.propertyIsEnumerable.call(ns, 'x')),
           t(() => Object.prototype.propertyIsEnumerable.call(ns, Symbol.toStringTag)),
           t(() => Array.isArray(ns)),
           t(() => typeof ns),
           t(() => ns instanceof Object),
           t(() => Object.prototype.isPrototypeOf.call(Object.prototype, ns)),
           t(() => String(ns)),
           t(() => String(s)),
           t(() => Object.prototype.toString.call(e)),
           t(() => typeof structuredClone),
           t(() => {{ class C extends ns {{}} }}),
           t(() => new ns()),
           t(() => ns()),
           t(() => Object.prototype.toString.call(Object.create(ns))),
         ].join();"
    );
    let out = out_of(
        &[
            ("./a.js", "export let x = 1;"),
            ("./e.js", "export {};"),
            ("./s.js", "export function toString() { return 'T'; }"),
        ],
        &root,
    );
    assert_eq!(
        out,
        "true,undefined,false,TypeError,true,TypeError,false,true,TypeError,false,true,true,\
         true,true,true,TypeError,true,true,true,false,false,true,false,1,Module,undefined,\
         false,TypeError,TypeError,true,true,TypeError,x,true,x,1,1,{\"x\":1},{\"x\":1},\
         {\"x\":1},true,true,true,false,false,object,false,false,TypeError,T,[object Module],\
         undefined,TypeError,TypeError,TypeError,[object Module]"
    );
}

/// An uninitialized binding through every door that reads [[GetOwnProperty]] or
/// [[Get]] (a `ReferenceError`), and the doors that read only the keys (no error); also through
/// a prototype chain and a Proxy.
#[test]
fn uninitialized_bindings_through_every_door() {
    let a = format!(
        "import * as self from './a.js';
         {TRY_JS}
         const o = Object.create(self);
         globalThis.out = [
           t(() => Object.entries(self)),
           t(() => Object.values(self)),
           t(() => {{ for (const k in self) {{}} return 'done'; }}),
           t(() => JSON.stringify(self)),
           t(() => Object.assign({{}}, self)),
           t(() => ({{ ...self }})),
           t(() => Object.getOwnPropertyDescriptors(self)),
           t(() => Object.isFrozen(self)),
           t(() => Object.isSealed(self)),
           t(() => Object.seal(self) === self),
           t(() => Object.freeze(self) === self),
           t(() => Reflect.defineProperty(self, 'a', {{}})),
           t(() => Object.prototype.propertyIsEnumerable.call(self, 'a')),
           t(() => Object.getOwnPropertyNames(self).join('|')),
           t(() => Reflect.set(self, 'a', 1)),
           t(() => Reflect.has(self, 'a')),
           t(() => Object.isExtensible(self)),
           t(() => Object.prototype.toString.call(self)),
           t(() => Reflect.get(o, 'a')),
           t(() => o.f()),
           t(() => 'a' in o),
           t(() => Object.keys(o).length),
           t(() => {{ for (const k in o) {{}} return 'done'; }}),
           t(() => Reflect.set(o, 'a', 1)),
           t(() => Object.hasOwn(o, 'a')),
           t(() => new Proxy(self, {{}}).a),
           t(() => Reflect.ownKeys(new Proxy(self, {{ ownKeys(target) {{ return Reflect.ownKeys(target); }} }})).length),
         ].join();
         export let a = 1;
         export function f() {{ return 'f'; }}"
    );
    let out = out_of(&[("./a.js", &a)], "import './a.js';");
    assert_eq!(
        out,
        "ReferenceError,ReferenceError,ReferenceError,ReferenceError,ReferenceError,\
         ReferenceError,ReferenceError,ReferenceError,ReferenceError,ReferenceError,\
         ReferenceError,ReferenceError,ReferenceError,a|f,false,true,false,[object Module],\
         ReferenceError,f,true,0,ReferenceError,false,false,ReferenceError,ReferenceError"
    );
}

/// A Proxy whose target is a namespace, with and without traps, against the
/// invariants of a target that is not extensible and whose exports are non-configurable and
/// writable.
#[test]
fn a_proxy_of_a_namespace_keeps_the_invariants() {
    let root = format!(
        "import * as ns from './a.js';
         {TRY_JS}
         const p = new Proxy(ns, {{}});
         globalThis.out = [
           t(() => Reflect.ownKeys(p).length),
           t(() => Object.keys(p).join()),
           t(() => p.x),
           t(() => Reflect.set(p, 'x', 2)),
           t(() => Object.isExtensible(p)),
           t(() => Object.getPrototypeOf(p)),
           t(() => Object.prototype.toString.call(p)),
           t(() => new Proxy(ns, {{ get() {{ return 5; }} }}).x),
           t(() => Object.getOwnPropertyDescriptor(new Proxy(ns, {{ getOwnPropertyDescriptor() {{ return undefined; }} }}), 'x')),
           t(() => Object.getOwnPropertyDescriptor(new Proxy(ns, {{ getOwnPropertyDescriptor() {{ return {{ value: 2, writable: true, enumerable: true, configurable: false }}; }} }}), 'x').value),
           t(() => Reflect.ownKeys(new Proxy(ns, {{ ownKeys() {{ return []; }} }}))),
           t(() => 'x' in new Proxy(ns, {{ has() {{ return false; }} }})),
           t(() => Reflect.deleteProperty(new Proxy(ns, {{ deleteProperty() {{ return true; }} }}), 'x')),
           t(() => Reflect.defineProperty(new Proxy(ns, {{ defineProperty() {{ return true; }} }}), 'z', {{ value: 1 }})),
           t(() => Reflect.set(new Proxy(ns, {{ set() {{ return true; }} }}), 'x', 9)),
           t(() => ns.x),
           t(() => Object.getPrototypeOf(new Proxy(ns, {{ getPrototypeOf() {{ return {{}}; }} }}))),
           t(() => Object.isExtensible(new Proxy(ns, {{ isExtensible() {{ return true; }} }}))),
           t(() => Reflect.preventExtensions(new Proxy(ns, {{ preventExtensions() {{ return true; }} }}))),
           t(() => Reflect.setPrototypeOf(new Proxy(ns, {{ setPrototypeOf() {{ return true; }} }}), {{}})),
           t(() => Array.isArray(p)),
         ].join();"
    );
    let out = out_of(&[("./a.js", "export let x = 1;")], &root);
    assert_eq!(
        out,
        "2,x,1,false,false,null,[object Module],5,TypeError,2,TypeError,TypeError,TypeError,\
         TypeError,true,1,TypeError,TypeError,true,TypeError,false"
    );
}

/// Names that differ in length only, an index against a String of digits that is no
/// index (`"00"`, `"4294967295"`), `__proto__`, and a pair against U+E000, sorted by code units;
/// each is found by the lookup, and the keys a spread and `Object.assign` copy are the keys an
/// ordinary object and an Array order as indices.
#[test]
fn export_names_sort_by_code_units_and_keep_their_keys() {
    let a = r#"let v = 'v';
        export { v as "", v as "0", v as "00", v as "01", v as "1", v as "10", v as "4294967294",
                 v as "4294967295", v as "__proto__", v as "a", v as "aa", v as "aaa",
                 v as "\u{10000}", v as "\u{E000}" };"#;
    let root = "import * as ns from './a.js';
         const shown = (k) => k.length > 0 && k.charCodeAt(0) > 0x7f ? k.codePointAt(0).toString(16) : k;
         const keys = Object.keys(ns);
         const c = { b: 1, ...ns };
         const array = Object.assign([], ns);
         globalThis.out = [
           keys.map(shown).join('|'),
           keys.every(k => ns[k] === 'v'),
           ns[0], ns[1], ns[10], ns[4294967294], ns['4294967295'], ns.__proto__,
           0 in ns, 2 in ns, '4294967295' in ns, '000' in ns,
           Object.keys(c).map(shown).join('|'),
           c[0], c[4294967294], Object.getPrototypeOf(c) === Object.prototype,
           Object.keys(array).filter(k => k === '0' || k === '1' || k === '10').join('|'),
           array.length,
         ].join(' ');";
    let out = out_of(&[("./a.js", a)], root);
    assert_eq!(
        out,
        "|0|00|01|1|10|4294967294|4294967295|__proto__|a|aa|aaa|10000|e000 true v v v v v v \
         true false true false \
         0|1|10|4294967294|b||00|01|4294967295|__proto__|a|aa|aaa|10000|e000 v v true 0|1|10 \
         4294967295"
    );
}

/// A name two star exports reach at one binding is listed once, a star export of the
/// module itself adds nothing, an ambiguous name is left out, a local export wins over the star
/// exports; an indirect export that does not resolve makes the link a `SyntaxError`.
#[test]
fn star_exports_list_a_name_once_and_leave_out_the_ambiguous() {
    let sources = [
        ("./d.js", "export let x = 'dx';"),
        ("./e.js", "export let x = 'ex';"),
        ("./b.js", "export * from './d.js';"),
        (
            "./c.js",
            "export * from './d.js'; export { x as y } from './d.js';",
        ),
        (
            "./a.js",
            "export * from './b.js'; export * from './c.js'; export * from './a.js'; export let z = 'z';",
        ),
        ("./f.js", "export * from './d.js'; export * from './e.js';"),
        (
            "./g.js",
            "export * from './d.js'; export * from './e.js'; export let x = 'gx';",
        ),
        ("./bad.js", "export { nope } from './d.js';"),
    ];
    let out = out_of(
        &sources,
        "import * as a from './a.js'; import * as f from './f.js'; import * as g from './g.js';
         globalThis.out = [
           Reflect.ownKeys(a).length, Object.keys(a).join('|'), a.x, a.y, a.z,
           Object.keys(f).join('|'), 'x' in f, f.x,
           Object.keys(g).join('|'), g.x,
         ].join();",
    );
    assert_eq!(out, "4,x|y|z,dx,dx,z,,false,,x,gx");
    let out = out_of(&sources, "import * as ns from './bad.js';");
    assert!(out.starts_with("link threw SyntaxError"), "{out}");
}

/// Two modules of a cycle import each other's namespace; the module that runs first
/// reads a `let` of the other (a `ReferenceError`) and a function (its value); `import x, * as
/// ns`; a namespace that an `export * as` names and no `import * as` made before is made at its
/// first [[Get]], one object.
#[test]
fn namespaces_in_a_cycle_read_before_and_after_their_bodies() {
    let b = format!(
        "import * as na from './a.js';
         {TRY_JS}
         globalThis.seenB = [t(() => na.ax), t(() => na.af()), t(() => Object.keys(na)),
           t(() => Reflect.ownKeys(na).length), 'ax' in na].join();
         export let bx = 'bx';"
    );
    let sources = [
        (
            "./a.js",
            "import * as nb from './b.js';
             export let ax = 'ax';
             export function af() { return 'af'; }
             globalThis.seenA = [typeof nb, nb.bx, Object.keys(nb).join('|')].join();",
        ),
        ("./b.js", b.as_str()),
        ("./c.js", "export default 'd'; export let y = 'y';"),
        ("./lz.js", "export * as inner from './deep.js';"),
        ("./deep.js", "export let q = 'q';"),
    ];
    let out = out_of(
        &sources,
        "import './a.js';
         import x, * as cn from './c.js';
         import * as lz from './lz.js';
         globalThis.out = [globalThis.seenB, globalThis.seenA, x, cn.default, cn.y,
           Object.keys(cn).join('|'), lz.inner.q, lz.inner === lz.inner,
           Object.keys(lz.inner).join('|'),
           Object.getOwnPropertyDescriptor(lz, 'inner').value === lz.inner,
           Object.prototype.toString.call(lz.inner)].join(' ');",
    );
    assert_eq!(
        out,
        "ReferenceError,af,ReferenceError,3,true object,bx,bx d d y default|y q true q true \
         [object Module]"
    );
}

/// A namespace held only as a `WeakMap` key and in a `WeakSet` does not keep its
/// module: once the host drops the graph, two collections free the module.
#[test]
fn a_namespace_held_only_weakly_goes_with_its_module() {
    let (mut agent, realm) = agent_with(limits(), &[("./a.js", "export let x = 'x';")]);
    let a_tag: HostDefined = Rc::new(Tag);
    agent
        .host_mut()
        .state_mut::<Graph>()
        .defined
        .push(("./a.js".to_string(), Rc::clone(&a_tag)));
    let root = loaded(
        &mut agent,
        &realm,
        "import * as ns from './a.js';
         globalThis.wm = new WeakMap([[ns, 'v']]); globalThis.ws = new WeakSet([ns]);",
    );
    assert_eq!(link_and_evaluate(&mut agent, &realm, &root), Ok(()));
    drop(root);
    let state = agent.host_mut().state_mut::<Graph>();
    state.parsed.clear();
    state.defined.clear();
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    assert_eq!(
        Rc::strong_count(&a_tag),
        1,
        "the module goes with its namespace"
    );
    assert_eq!(
        read(&mut agent, &realm, "typeof wm + ' ' + typeof ws"),
        "object object"
    );
}

/// The module keeps its namespace ([[Namespace]] is traced): after the first graph
/// is dropped and collected, with the namespace held by nothing but its module (and weakly as a
/// `WeakMap` key), a second graph's `import * as` answers the same object.
#[test]
fn the_module_keeps_its_namespace() {
    let (mut agent, realm) = agent_with(limits(), &[]);
    let a = module(&mut agent, &realm, "export let x = 'x';", None);
    let a_ref = agent
        .with_cx(&realm, |cx| cx.module_ref(&a))
        .unwrap()
        .unwrap();
    agent
        .host_mut()
        .state_mut::<Graph>()
        .parsed
        .push(("./a.js".to_string(), a_ref));
    let first = loaded(
        &mut agent,
        &realm,
        "import * as n from './a.js'; globalThis.wm = new WeakMap([[n, 'first']]);",
    );
    assert_eq!(link_and_evaluate(&mut agent, &realm, &first), Ok(()));
    drop(first);
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    }
    let second = loaded(
        &mut agent,
        &realm,
        "import * as again from './a.js'; globalThis.out = String(wm.get(again)) + ' ' + again.x;",
    );
    assert_eq!(link_and_evaluate(&mut agent, &realm, &second), Ok(()));
    assert_eq!(read(&mut agent, &realm, "globalThis.out"), "first x");
    drop(a);
}

/// Collect, then charge the host so that `room` bytes of the budget are left.
fn leave_room(agent: &mut Agent<Scripted>, realm: &Realm, room: u64) -> swell::HostBytes {
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let used = agent.heap_bytes().unwrap();
    agent
        .with_cx(realm, |cx| {
            cx.charge_host_bytes(limits().memory_bytes - used - room)
                .unwrap()
        })
        .unwrap()
}

/// The statuses of the modules the host parsed.
fn module_statuses(agent: &mut Agent<Scripted>, realm: &Realm) -> Vec<(String, ModuleStatus)> {
    let parsed = agent.host_mut().state_mut::<Graph>().parsed.clone();
    agent
        .with_cx(realm, |cx| {
            parsed
                .iter()
                .map(|(name, module)| (name.clone(), cx.module_status(*module).unwrap()))
                .collect()
        })
        .unwrap()
}

/// The graph of the budget sweeps: two namespace imports, one of them also reached through an
/// `export * as`.
const SWEEP_ROOT: &str = "import * as a from './a.js'; import * as b from './b.js';
     globalThis.out = [Object.keys(a).length, a.e7, b.inner === a, b.y].join();";

/// HOST-75 with namespaces: a `link` the memory budget ends leaves every module
/// `Unlinked`, at every room from 0 up in steps of 16 bytes until it links, and the link that
/// succeeds evaluates with the exports right. The live bytes after a collection grow over the
/// attempts by at most one step more than the same sweep over a graph of named imports only
/// grows: the one namespace kept on its module ([[Namespace]] is not reset by a failed link).
#[test]
fn a_link_the_memory_budget_ends_leaves_every_module_unlinked() {
    let eight = exports(8);
    let plain = memory_sweep(
        &[
            ("./a.js", eight.as_str()),
            (
                "./b.js",
                "export { e7 as inner } from './a.js'; export let y = 1;",
            ),
        ],
        "import { e7 } from './a.js'; import { inner, y } from './b.js';
         globalThis.out = [8, e7, inner === e7, y].join();",
    );
    let namespaces = memory_sweep(
        &[
            ("./a.js", eight.as_str()),
            (
                "./b.js",
                "export * as inner from './a.js'; export let y = 1;",
            ),
        ],
        SWEEP_ROOT,
    );
    assert!(
        namespaces.len() <= plain.len() + 1,
        "live bytes after a collection, namespaces {namespaces:?}, named imports {plain:?}"
    );
}

/// The sweep of [`a_link_the_memory_budget_ends_leaves_every_module_unlinked`] over
/// the graph of `root`: the distinct live bytes read after the collection that follows each
/// terminated `link`.
fn memory_sweep(sources: &[(&str, &str)], root: &str) -> Vec<u64> {
    let (mut agent, realm) = agent_with(limits(), sources);
    let root = loaded(&mut agent, &realm, root);
    let mut readings = Vec::new();
    let mut room = 0;
    loop {
        let eaten = leave_room(&mut agent, &realm, room);
        let answer = agent.link(&root).unwrap();
        drop(eaten);
        match answer {
            Outcome::Terminated(swell::Termination::MemoryBudget) => {
                let mut statuses = module_statuses(&mut agent, &realm);
                statuses.push(("root".to_string(), agent.module_status(&root).unwrap()));
                assert!(
                    statuses.iter().all(|(_, s)| *s == ModuleStatus::Unlinked),
                    "room {room}: {statuses:?}"
                );
                assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
                readings.push(agent.live_bytes().unwrap());
            }
            Outcome::Normal(()) => break,
            other => panic!("room {room}: link answered {other:?}"),
        }
        room += 16;
        assert!(room < 1 << 20, "no link at {room} bytes of room");
    }
    assert!(!readings.is_empty());
    let mut distinct = readings.clone();
    distinct.dedup();
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let promise = match agent.evaluate_module(&root).unwrap() {
        Outcome::Normal(promise) => promise,
        other => panic!("evaluate_module answered {other:?}"),
    };
    assert!(matches!(
        agent.promise_state(&promise).unwrap(),
        PromiseState::Fulfilled(_)
    ));
    assert_eq!(read(&mut agent, &realm, "globalThis.out"), "8,7,true,1");
    distinct
}

/// HOST-75 with namespaces: a `link` the step budget ends leaves every module
/// `Unlinked`, at every step budget that loads the graph and does not link it; the first budget
/// that links evaluates with the exports right.
#[test]
fn a_link_the_step_budget_ends_leaves_every_module_unlinked() {
    let eight = exports(8);
    let sources = [
        ("./a.js", eight.as_str()),
        (
            "./b.js",
            "export * as inner from './a.js'; export let y = 1;",
        ),
    ];
    let (mut ended, mut linked) = (0, false);
    for steps in 1..=2_000 {
        let (mut agent, realm) = agent_with(
            Limits {
                steps_per_entry: steps,
                ..limits()
            },
            &sources,
        );
        let root = module(&mut agent, &realm, SWEEP_ROOT, None);
        let Outcome::Normal(graph) = agent.load_requested_modules(&root, None).unwrap() else {
            continue;
        };
        if !matches!(
            agent.promise_state(&graph).unwrap(),
            PromiseState::Fulfilled(_)
        ) {
            continue;
        }
        match agent.link(&root).unwrap() {
            Outcome::Terminated(swell::Termination::StepBudget) => {
                ended += 1;
                let mut statuses = module_statuses(&mut agent, &realm);
                statuses.push(("root".to_string(), agent.module_status(&root).unwrap()));
                assert!(
                    statuses.iter().all(|(_, s)| *s == ModuleStatus::Unlinked),
                    "{steps} steps: {statuses:?}"
                );
            }
            Outcome::Normal(()) => {
                linked = true;
                let mut statuses = module_statuses(&mut agent, &realm);
                statuses.push(("root".to_string(), agent.module_status(&root).unwrap()));
                assert!(
                    statuses.iter().all(|(_, s)| *s == ModuleStatus::Linked),
                    "{steps} steps: {statuses:?}"
                );
                break;
            }
            other => panic!("{steps} steps: link answered {other:?}"),
        }
    }
    assert!(ended > 0 && linked, "ended {ended}, linked {linked}");
}

/// The syntax around namespaces. A lone surrogate as an export name, `import * as
/// await`, `import * as eval`, a namespace import and a `let` of one name, `export * as` and a
/// local export of one name, `export * as default` beside `export default` are early errors;
/// `export * as "a b"` and `export * as default` parse; the holds that stand still refuse, and
/// `import.meta` parses beside a namespace import.
#[test]
fn the_syntax_around_namespaces_still_answers() {
    let (mut agent, realm) = agent_with(limits(), &[]);
    let mut answers = Vec::new();
    for source in [
        r#"let v; export { v as "\uD800" };"#,
        "import * as await from './a.js';",
        "import * as eval from './a.js';",
        "import * as ns from './a.js'; let ns;",
        "export * as ns from './a.js'; export let ns;",
        "export * as default from './a.js'; export default 1;",
        r#"export * as "a b" from './a.js';"#,
        "export * as default from './a.js';",
        "await 0;",
        "import.meta;",
        "import('./a.js');",
        "import * as ns from './a.js'; import.meta;",
    ] {
        let answer = match agent
            .parse_module(&realm, Source::Utf8(source), None)
            .unwrap()
        {
            Parsed::Parsed(_) => "parsed".to_string(),
            Parsed::Errors(errors) => shown(&mut agent, &realm, &errors[0]),
            Parsed::Terminated(termination) => format!("{termination:?}"),
        };
        answers.push(answer);
    }
    let kinds: Vec<&str> = answers
        .iter()
        .map(|answer| answer.split(':').next().unwrap())
        .collect();
    assert_eq!(
        &kinds[..8],
        [
            "SyntaxError",
            "SyntaxError",
            "SyntaxError",
            "SyntaxError",
            "SyntaxError",
            "SyntaxError",
            "parsed",
            "parsed"
        ],
        "{answers:?}"
    );
    for (answer, expected) in answers[8..].iter().zip([
        "top-level await is not supported before slice 11",
        "parsed",
        "dynamic import is not supported before slice 11",
        "parsed",
    ]) {
        assert!(answer.contains(expected), "{answers:?}");
    }
}

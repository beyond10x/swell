//! The runner's host (design, decision 11; test262 `INTERPRETING.md`, "Host-Defined
//! Functions"): the [`Host`] of every agent the runner makes, and the two host-defined globals
//! a case may call, `print` and `$262` with `createRealm`, `evalScript`, `gc`, `IsHTMLDDA`,
//! `global` and `detachArrayBuffer`. The other member of `$262` comes with its slice:
//! `AbstractModuleSource` (11); `agent` is excluded (decision 1).
//!
//! `$262.gc()` asks for a full collection (`Cx::request_collection`) and answers `undefined`:
//! the collection runs at the next safe point of the running entry, or at the end of the entry.
//! A target that a `WeakRef` made or `deref()` read is kept until the microtask checkpoint
//! after the case's script returns (`#sec-clear-kept-objects`), so a case cannot see such a
//! target cleared before its script ends.
//!
//! `$262.evalScript(sourceText)` follows the steps `INTERPRETING.md` gives: ParseScript
//! (`#sec-parse-script`) of the string in the current realm; if that answers a list of errors,
//! a throw completion of the first; otherwise ScriptEvaluation
//! (`#sec-runtime-semantics-scriptevaluation`) of the script. The current realm while a host
//! function runs is its [[Realm]], so each realm has its own `evalScript`, and the host keeps
//! every realm of the run, the first one included, beside the `evalScript` made in it: a call
//! finds its realm by its callee. A refusal of the parser or its nesting limit inside the string
//! is a `SyntaxError` like an error of the grammar and is thrown as one, but it is not an error
//! a case can ask for (`run.rs`): the first such error marks the run, as `createRealm` marks a
//! run that wants another realm, and `run.rs` fails a marked run.
//!
//! `$262.createRealm` creates "a new ECMAScript Realm, defines this API on the new realm's global
//! object, and returns the `$262` property of the new realm's global object". A host function
//! reaches the agent through `Cx`, and `Cx` creates no realm (`docs/design/host-interface.md`,
//! decision 7: `create_realm` is an entry point of `Agent`). So the run creates its realms before
//! the case runs, and `createRealm` hands out the next one: each call gets a realm no code has
//! touched, made in call order. A call that finds none left marks the run and sets the agent's
//! interrupt (HOST-96), and the run is made again with more realms (`run.rs`).
//!
//! This is a workaround for this slice, recorded for the design: a run that calls `createRealm`
//! more often than realms were made is run again from the start, and every run pays for the
//! realms made for it whether it calls `createRealm` or not. What replaces it is a way for a host
//! function to create a realm in its own agent, a `create_realm` on `Cx` (or a hook the engine
//! calls back), which the host interface does not have; then `createRealm` makes its realm when
//! it is called, and the realms made before the run and the runs made again go.
//!
//! The loader of a module run (design, decision 11): `host_load_imported_module` resolves the specifier `./name` (or `./dir/name`, `../name`)
//! against the directory of the referring module's file, which the module's [[HostDefined]]
//! names ([`ModulePath`]), within the directory of the case; it reads and parses each file once
//! a run (one module per resolved path, so a cycle loads each file once) and finishes every load
//! inside the hook. The host supports the import attribute `type` (`SUPPORTED_IMPORT_ATTRIBUTES`):
//! a request with `type` `"json"` is finished with `parse_json_module` of the file, a request
//! whose `type` is another value with a thrown `TypeError`, and a request without `type` with
//! the file parsed as source text, a `.json` file too, whose parse fails as any invalid
//! module's (`story:json-modules`). A file that cannot be read is finished with a thrown
//! `Error` naming its path.

use std::any::Any;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use swell::{
    Abrupt, Agent, Brand, Completion, Cx, ErrorKind, HookCx, Host, HostCall, HostData, HostDefined,
    HostError, HostObjectSpec, InterruptHandle, Job, LoadRequest, Module, ModuleRef, ObjectRef,
    Outcome, Parsed, PropertyDescriptor, PropertyKey, Prototype, Realm, RealmRef, Referrer, Root,
    Source, Termination, Tracer, Value, ValueKind,
};
use swell_syntax::{MessageKind, message_kind};

use crate::run::without_position;

/// The brand of the `$262` objects.
const BRAND_262: Brand = Brand(262);

/// What the runner answers when the global object or `Object.prototype` of a new realm is not an
/// object, which the engine guarantees it is.
const NOT_AN_OBJECT: HostError = HostError::WrongKind {
    expected: ValueKind::Object,
};

/// A refusal of the parser or its nesting limit that `$262.evalScript` met: the kind and the
/// `message` of the `SyntaxError` it threw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EvalScriptMark {
    pub(crate) kind: MessageKind,
    pub(crate) message: String,
}

/// The host of one run.
#[derive(Default)]
pub(crate) struct RunnerHost {
    /// The `$262` objects of the realms made for `createRealm` that no call has taken yet, in
    /// the order they were made.
    spare: VecDeque<Root>,
    /// The `$262` objects `createRealm` handed out.
    kept: Vec<Root>,
    /// Every realm of the run in the order it was made, the first one included, and beside each
    /// the `evalScript` function made in it, at the same index.
    realms: Vec<Rc<Realm>>,
    eval_scripts: Vec<Root>,
    /// `createRealm` was called when no realm was left.
    pub(crate) wanted_realm: bool,
    /// The first refusal or nesting limit `evalScript` met.
    pub(crate) eval_script_mark: Option<EvalScriptMark>,
    /// The agent's interrupt handle.
    pub(crate) interrupt: Option<InterruptHandle>,
    /// What `print` received, each as its string value.
    pub(crate) printed: Vec<String>,
    /// The generic and timeout jobs the engine handed over: kept, never performed. They come
    /// with `Atomics.waitAsync` (slice 14).
    jobs: Vec<Job>,
    /// The case of the run, for the loader.
    pub(crate) module_case: Option<ModuleCase>,
    /// The modules the loader parsed during the run, one per resolved path and kind (`true`
    /// for a JSON module): handles the [[LoadedModules]] of their referrers keep alive, read
    /// again only while the agent still has their module. A module's referrers hold it only
    /// as long as they live (a script's list goes with the script), so a handle can outlive
    /// its module; a handle carries its slot's generation, so `module_status` answers an error
    /// for it, and the loader drops it and parses the file anew.
    pub(crate) loaded: Vec<(String, bool, ModuleRef)>,
    /// What the run's clock answers at its next read, in nanoseconds since the epoch
    /// (`host_system_utc_epoch_nanoseconds`).
    clock: i128,
}

/// What the run's clock moves at every read: 1 ms, in nanoseconds.
const CLOCK_STEP: i128 = 1_000_000;

/// The [[HostDefined]] of every module of a module run: the path of its file, relative to the
/// checkout, which the loader resolves a request of the module against.
pub(crate) struct ModulePath(pub(crate) String);

impl HostData for ModulePath {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// The case of a run: the checkout, the case's path in it, which a request of the case's
/// script, of the code it evaluates and of the realm resolves against, and, for a module run,
/// its module.
pub(crate) struct ModuleCase {
    pub(crate) checkout: PathBuf,
    pub(crate) path: String,
    pub(crate) module: Option<Rc<Module>>,
}

/// The path of the module whose [[HostDefined]] is `host_defined`, when it is a [`ModulePath`].
pub(crate) fn module_path(host_defined: Option<HostDefined>) -> Option<String> {
    let any: Rc<dyn Any> = host_defined?;
    any.downcast_ref::<ModulePath>().map(|path| path.0.clone())
}

/// The specifier `specifier` (`./name`, `./dir/name`, `../name`) resolved against the
/// directory of `referrer`, a path relative to the checkout; `None` for another form or a path
/// outside the directory `root`.
fn resolve(referrer: &str, specifier: &str, root: &str) -> Option<String> {
    if !(specifier.starts_with("./") || specifier.starts_with("../")) {
        return None;
    }
    let mut parts: Vec<&str> = referrer.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let path = parts.join("/");
    let within = path
        .strip_prefix(root)
        .is_some_and(|rest| rest.starts_with('/'));
    within.then_some(path)
}

/// The directory of the file `path`, relative to the checkout.
fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// The value of the attribute `type` of `request`, when it has one.
fn type_attribute(request: &LoadRequest) -> Option<String> {
    request
        .attributes()
        .iter()
        .find(|attribute| attribute.key.iter().copied().eq("type".encode_utf16()))
        .map(|attribute| String::from_utf16_lossy(&attribute.value))
}

/// The answer of the loader to `request` (design, decision 11): the module of the resolved
/// path and kind (the case's own, one the run loaded, or the file parsed now: a JSON module
/// for `type` `"json"`, else a source text module), or a value to throw: a `TypeError` for
/// another `type`, an `Error` naming a file that cannot be read or a specifier that names no
/// file within the case's directory, the first parse error of the file, or the `SyntaxError`
/// of a JSON text that is not JSON. `None` when the agent ended the parse or the error could
/// not be made: the request is dropped and the graph's promise stays pending.
fn load(
    cx: &mut HookCx<'_, RunnerHost>,
    request: &LoadRequest,
) -> Option<Result<ModuleRef, Value>> {
    let specifier = String::from_utf16_lossy(request.specifier());
    let json = match type_attribute(request) {
        None => false,
        Some(kind) if kind == "json" => true,
        Some(kind) => {
            let message = format!("{specifier}: the module type {kind:?} is not supported");
            return throw(cx, ErrorKind::TypeError, &message);
        }
    };
    let Some(case) = cx.host().module_case.as_ref() else {
        return throw(cx, ErrorKind::Error, "a load outside a run");
    };
    let (checkout, case_path, case_module) = (
        case.checkout.clone(),
        case.path.clone(),
        case.module.as_ref().map(Rc::clone),
    );
    // The script of the case, the code it evaluates and the realm resolve against the case's
    // path (`story:dynamic-import`).
    let referrer = match request.referrer() {
        Referrer::Module(module) => module_path(cx.module_host_defined(module).ok().flatten()),
        Referrer::Script(_) | Referrer::Realm(_) => Some(case_path.clone()),
    };
    let Some(path) = referrer.and_then(|r| resolve(&r, &specifier, directory(&case_path))) else {
        let message = format!("{specifier}: names no file within the case's directory");
        return throw(cx, ErrorKind::Error, &message);
    };
    if path == case_path
        && !json
        && let Some(case_module) = case_module
    {
        return cx.module_ref(&case_module).ok().map(Ok);
    }
    let found = cx
        .host()
        .loaded
        .iter()
        .find(|(p, j, _)| *p == path && *j == json)
        .map(|(_, _, module)| *module);
    if let Some(module) = found {
        if cx.module_status(module).is_ok() {
            return Some(Ok(module));
        }
        cx.host_mut()
            .loaded
            .retain(|(p, j, _)| !(*p == path && *j == json));
    }
    let text = match fs::read_to_string(checkout.join(&path)) {
        Ok(text) => text,
        Err(error) => {
            let message = format!("{path}: cannot be read: {error}");
            return throw(cx, ErrorKind::Error, &message);
        }
    };
    let realm = first_realm(cx)?;
    if json {
        return match cx.parse_json_module(realm, Source::Utf8(&text)).ok()? {
            Ok(module) => {
                cx.host_mut().loaded.push((path, true, module));
                Some(Ok(module))
            }
            Err(Abrupt::Throw(thrown)) => Some(Err(thrown)),
            Err(Abrupt::Terminated(_)) => None,
        };
    }
    let defined: HostDefined = Rc::new(ModulePath(path.clone()));
    match cx
        .parse_module(realm, Source::Utf8(&text), Some(defined))
        .ok()?
    {
        Parsed::Parsed(module) => {
            cx.host_mut().loaded.push((path, false, module));
            Some(Ok(module))
        }
        Parsed::Errors(errors) => cx.get(errors.first()?).ok().map(Err),
        Parsed::Terminated(_) => None,
    }
}

/// The first realm of the run, where the loader parses its files and makes its errors.
fn first_realm(cx: &mut HookCx<'_, RunnerHost>) -> Option<RealmRef> {
    let realm = cx.host().realms.first().map(Rc::clone)?;
    cx.realm_ref(&realm).ok()
}

/// A new error of `kind` with `message`, as the loader's answer.
fn throw(
    cx: &mut HookCx<'_, RunnerHost>,
    kind: ErrorKind,
    message: &str,
) -> Option<Result<ModuleRef, Value>> {
    let realm = first_realm(cx)?;
    match cx.new_error(realm, kind, message) {
        Ok(Ok(error)) => Some(Err(Value::Object(error))),
        _ => None,
    }
}

impl Host for RunnerHost {
    /// The key of the attribute that names a module's type, the one key this host supports
    /// (`story:json-modules`).
    const SUPPORTED_IMPORT_ATTRIBUTES: &'static [&'static str] = &["type"];

    fn host_enqueue_generic_job(cx: &mut HookCx<'_, Self>, job: Job) {
        cx.host_mut().jobs.push(job);
    }

    fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Self>, job: Job, _milliseconds: f64) {
        cx.host_mut().jobs.push(job);
    }

    fn host_enqueue_finalization_registry_cleanup_job(cx: &mut HookCx<'_, Self>, job: Job) {
        cx.host_mut().jobs.push(job);
    }

    /// The loader: every load is finished inside the hook. A request the engine hands back
    /// (`FinishError`) is dropped, which leaves the graph's promise pending, and the run fails
    /// on that.
    fn host_load_imported_module(cx: &mut HookCx<'_, Self>, request: LoadRequest) {
        if let Some(result) = load(cx, &request) {
            drop(cx.finish_loading_imported_module(request, result));
        }
    }

    /// The run's clock: 0 at the first read of the run and 1 ms more at every read after, one
    /// count for every realm of the run. It moves so that a case that waits for the clock (a
    /// loop until `Date.now()` moved) ends; it counts reads, not time, so the lines the runner
    /// prints do not depend on when it runs.
    fn host_system_utc_epoch_nanoseconds(cx: &mut HookCx<'_, Self>, _global: ObjectRef) -> i128 {
        let host = cx.host_mut();
        let now = host.clock;
        host.clock = now.saturating_add(CLOCK_STEP);
        now
    }
}

/// Why a realm could not be made and given its globals.
pub(crate) enum SetupError {
    /// The engine ended the call.
    Terminated(Termination),
    /// Anything else, as text.
    Other(String),
}

impl From<HostError> for SetupError {
    fn from(error: HostError) -> Self {
        SetupError::Other(format!("host error {error:?}"))
    }
}

/// A new realm with `print` and `$262` on its global object, kept by the host with its
/// `evalScript`, and the root of its `$262`.
pub(crate) fn new_realm(agent: &mut Agent<RunnerHost>) -> Result<(Rc<Realm>, Root), SetupError> {
    let realm = match agent.create_realm(None, None)? {
        Outcome::Normal(realm) => Rc::new(realm),
        Outcome::Throw(_) => return Err(SetupError::Other("create_realm threw".to_string())),
        Outcome::Terminated(termination) => return Err(SetupError::Terminated(termination)),
    };
    let global = agent.global_object(&realm)?;
    let installed = agent.with_cx(&realm, |cx| install(cx, &realm, &global))?;
    match installed {
        Ok(Ok((dollar, eval_script))) => {
            let host = agent.host_mut();
            host.realms.push(Rc::clone(&realm));
            host.eval_scripts.push(eval_script);
            Ok((realm, dollar))
        }
        Ok(Err(Abrupt::Terminated(termination))) => Err(SetupError::Terminated(termination)),
        Ok(Err(Abrupt::Throw(_))) => Err(SetupError::Other(
            "defining print and $262 threw".to_string(),
        )),
        Err(error) => Err(error.into()),
    }
}

/// Keeps the `$262` of a realm made for a later `createRealm`.
pub(crate) fn keep_spare(agent: &mut Agent<RunnerHost>, dollar: Root) {
    agent.host_mut().spare.push_back(dollar);
}

/// Defines `print` and `$262` on the global object `global` holds, in `realm`; answers the roots
/// of `$262` and of its `evalScript`.
fn install(
    cx: &mut Cx<'_, RunnerHost>,
    realm: &Realm,
    global: &Root,
) -> Result<Completion<(Root, Root)>, HostError> {
    let realm_ref = cx.realm_ref(realm)?;
    let Value::Object(global) = cx.get(global)? else {
        return Err(NOT_AN_OBJECT);
    };
    let object_prototype = match object_prototype(cx, global)? {
        Ok(prototype) => prototype,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    let dollar = match cx.new_host_object(HostObjectSpec {
        prototype: Prototype::Object(object_prototype),
        brand: BRAND_262,
        data: None,
        error_kind: None,
        overrides: None,
    })? {
        Ok(dollar) => dollar,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    let print = match cx.new_host_function(realm_ref, "print", 1, print_steps, false, None)? {
        Ok(print) => print,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    let create_realm =
        match cx.new_host_function(realm_ref, "createRealm", 0, create_realm_steps, false, None)? {
            Ok(function) => function,
            Err(abrupt) => return Ok(Err(abrupt)),
        };
    let eval_script =
        match cx.new_host_function(realm_ref, "evalScript", 1, eval_script_steps, false, None)? {
            Ok(function) => function,
            Err(abrupt) => return Ok(Err(abrupt)),
        };
    let gc = match cx.new_host_function(realm_ref, "gc", 0, gc_steps, false, None)? {
        Ok(function) => function,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    let html_dda =
        match cx.new_html_dda_function(realm_ref, "IsHTMLDDA", 0, html_dda_steps, None)? {
            Ok(function) => function,
            Err(abrupt) => return Ok(Err(abrupt)),
        };
    let detach = match cx.new_host_function(
        realm_ref,
        "detachArrayBuffer",
        1,
        detach_array_buffer_steps,
        false,
        None,
    )? {
        Ok(function) => function,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    for (object, name, value) in [
        (dollar, "createRealm", Value::Object(create_realm)),
        (dollar, "evalScript", Value::Object(eval_script)),
        (dollar, "gc", Value::Object(gc)),
        (dollar, "IsHTMLDDA", Value::Object(html_dda)),
        (dollar, "global", Value::Object(global)),
        (dollar, "detachArrayBuffer", Value::Object(detach)),
        (global, "print", Value::Object(print)),
        (global, "$262", Value::Object(dollar)),
    ] {
        if let Err(abrupt) = define(cx, object, name, value)? {
            return Ok(Err(abrupt));
        }
    }
    let dollar = cx.root(Value::Object(dollar))?;
    let eval_script = cx.root(Value::Object(eval_script))?;
    Ok(Ok((dollar, eval_script)))
}

/// `%Object.prototype%` of the realm whose global object is `global`, read as `Object.prototype`
/// before any code ran.
fn object_prototype(
    cx: &mut Cx<'_, RunnerHost>,
    global: ObjectRef,
) -> Result<Completion<ObjectRef>, HostError> {
    let mut object = global;
    for name in ["Object", "prototype"] {
        let key = match cx.new_string(name) {
            Ok(key) => PropertyKey::String(key),
            Err(abrupt) => return Ok(Err(abrupt)),
        };
        match cx.get_property(object, key)? {
            Ok(Value::Object(found)) => object = found,
            Ok(_) => return Err(NOT_AN_OBJECT),
            Err(abrupt) => return Ok(Err(abrupt)),
        }
    }
    Ok(Ok(object))
}

/// Defines `name` on `object` as a writable, configurable, non-enumerable data property, as
/// the global functions of clause 19 are.
fn define(
    cx: &mut Cx<'_, RunnerHost>,
    object: ObjectRef,
    name: &str,
    value: Value,
) -> Result<Completion<()>, HostError> {
    let key = match cx.new_string(name) {
        Ok(key) => PropertyKey::String(key),
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    cx.define_property_or_throw(
        object,
        key,
        PropertyDescriptor {
            value: Some(value),
            writable: Some(true),
            enumerable: Some(false),
            configurable: Some(true),
            ..PropertyDescriptor::default()
        },
    )
}

/// `print(value)`: keeps ToString(value) (`#sec-tostring`) for the runner.
fn print_steps(cx: &mut Cx<'_, RunnerHost>, call: HostCall<'_>) -> Completion<Value> {
    let value = call.args.first().copied().unwrap_or(Value::Undefined);
    let string = fault_on_host_error(cx.to_string(value))??;
    let text = fault_on_host_error(cx.to_rust_string_lossy(string))?;
    cx.host_mut().printed.push(text);
    Ok(Value::Undefined)
}

/// `$262.IsHTMLDDA` (`INTERPRETING.md`, "Host-Defined Functions"; `#sec-IsHTMLDDA-internal-slot`):
/// a function with the [[IsHTMLDDA]] slot that answers `null` when called with no argument or
/// with `""`, and for every other call too.
fn html_dda_steps(_cx: &mut Cx<'_, RunnerHost>, _call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::Null)
}

/// `$262.createRealm()`: the `$262` of the next realm made for it. With none left, the run is
/// marked to be made again with more and is interrupted.
fn create_realm_steps(cx: &mut Cx<'_, RunnerHost>, _call: HostCall<'_>) -> Completion<Value> {
    let host = cx.host_mut();
    let Some(dollar) = host.spare.pop_front() else {
        host.wanted_realm = true;
        if let Some(interrupt) = &host.interrupt {
            interrupt.interrupt();
        }
        return Ok(Value::Undefined);
    };
    let value = fault_on_host_error(cx.get(&dollar))?;
    cx.host_mut().kept.push(dollar);
    Ok(value)
}

/// `$262.gc()` (`INTERPRETING.md`, "Host-Defined Functions"): a request for a full collection,
/// served at the next safe point or at the end of the entry; answers `undefined`.
fn gc_steps(cx: &mut Cx<'_, RunnerHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// `$262.evalScript(sourceText)` (`INTERPRETING.md`, "Host-Defined Functions"): ToString
/// (`#sec-tostring`) of the argument, ParseScript (`#sec-parse-script`) of its code units in the
/// realm of the function; a list of errors throws the first, and marks the run when it is a
/// refusal or the nesting limit; otherwise ScriptEvaluation
/// (`#sec-runtime-semantics-scriptevaluation`) of the script and its completion.
fn eval_script_steps(cx: &mut Cx<'_, RunnerHost>, call: HostCall<'_>) -> Completion<Value> {
    let source = call.args.first().copied().unwrap_or(Value::Undefined);
    let string = fault_on_host_error(cx.to_string(source))??;
    let units = fault_on_host_error(cx.to_utf16(string))?;
    let Some(realm) = fault_on_host_error(realm_of(cx, call.callee))? else {
        return Err(Abrupt::Terminated(Termination::EngineFault));
    };
    let parsed = fault_on_host_error(cx.parse_script(realm, Source::Utf16(&units), None))?;
    let script = match parsed {
        Parsed::Parsed(script) => script,
        Parsed::Errors(errors) => {
            let Some(first) = errors.first() else {
                return Err(Abrupt::Terminated(Termination::EngineFault));
            };
            let error = fault_on_host_error(cx.get(first))?;
            mark(cx, error)?;
            return Err(Abrupt::Throw(error));
        }
        Parsed::Terminated(termination) => return Err(Abrupt::Terminated(termination)),
    };
    fault_on_host_error(cx.evaluate_script(script))?
}

/// `$262.detachArrayBuffer(buffer)` (`INTERPRETING.md`, "Host-Defined Functions"): the
/// DetachArrayBuffer (`#sec-detacharraybuffer`) of the ArrayBuffer, with no key, and null. A
/// value that is not an ArrayBuffer is a `TypeError`.
fn detach_array_buffer_steps(cx: &mut Cx<'_, RunnerHost>, call: HostCall<'_>) -> Completion<Value> {
    let buffer = call.args.first().copied().unwrap_or(Value::Undefined);
    let object = fault_on_host_error(cx.to_object(buffer))??;
    fault_on_host_error(cx.detach_array_buffer(object))??;
    Ok(Value::Null)
}

/// The realm of the `evalScript` function `callee`: the realm the host keeps at the index of
/// that function. The host data of a host function cannot be read back through `Cx`
/// (`host_data` reads host objects only), so the function is found among those the host keeps.
/// `get` takes the context mutably, so the roots are taken out of the host for the reads and
/// put back before the answer: the reads run no code and reach no hook.
fn realm_of(cx: &mut Cx<'_, RunnerHost>, callee: ObjectRef) -> Result<Option<RealmRef>, HostError> {
    let eval_scripts = std::mem::take(&mut cx.host_mut().eval_scripts);
    let found = index_of(cx, &eval_scripts, callee);
    cx.host_mut().eval_scripts = eval_scripts;
    let Some(realm) = found?.and_then(|index| cx.host().realms.get(index).map(Rc::clone)) else {
        return Ok(None);
    };
    cx.realm_ref(&realm).map(Some)
}

/// The index of the root among `eval_scripts` that holds `callee`.
fn index_of(
    cx: &mut Cx<'_, RunnerHost>,
    eval_scripts: &[Root],
    callee: ObjectRef,
) -> Result<Option<usize>, HostError> {
    for (index, eval_script) in eval_scripts.iter().enumerate() {
        if cx.get(eval_script)? == Value::Object(callee) {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

/// Marks the run when `error`, the first error ParseScript gave, is a refusal or the nesting
/// limit, read from its `message` as `run.rs` reads one; the first mark stays.
fn mark(cx: &mut Cx<'_, RunnerHost>, error: Value) -> Completion<()> {
    let Value::Object(object) = error else {
        return Ok(());
    };
    let key = PropertyKey::String(cx.new_string("message")?);
    let Value::String(message) = fault_on_host_error(cx.get_property(object, key))?? else {
        return Ok(());
    };
    let message = fault_on_host_error(cx.to_rust_string_lossy(message))?;
    let kind = message_kind(without_position(&message));
    let host = cx.host_mut();
    if matches!(
        kind,
        MessageKind::Refusal { .. } | MessageKind::Nesting { .. }
    ) && host.eval_script_mark.is_none()
    {
        host.eval_script_mark = Some(EvalScriptMark { kind, message });
    }
    Ok(())
}

/// A host error on a handle the engine gave this host is a broken engine invariant: the run
/// ends in `Terminated(EngineFault)` (`docs/design/host-interface.md`, decision 6).
fn fault_on_host_error<T>(result: Result<T, HostError>) -> Completion<T> {
    result.map_err(|_| Abrupt::Terminated(Termination::EngineFault))
}

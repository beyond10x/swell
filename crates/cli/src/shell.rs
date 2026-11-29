//! One run of the shell: its host, its two globals, its loader of module files and the exit
//! status of each outcome.

use std::any::Any;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use swell::{
    Abrupt, Agent, Brand, Completion, Cx, ErrorKind, HookCx, Host, HostCall, HostData, HostDefined,
    HostError, HostIntrinsic, HostObjectSpec, Job, Limits, LoadRequest, ModuleRef, ObjectRef,
    Outcome, Parsed, PromiseState, PropertyDescriptor, PropertyKey, Prototype, Realm, RealmRef,
    Referrer, Root, Seeds, Source, Termination, Tracer, Value,
};
use swell_syntax::{MessageKind, message_kind};

pub const NORMAL: u8 = 0;
pub const THROW: u8 = 1;
pub const SYNTAX_ERROR: u8 = 2;
pub const STEP_BUDGET: u8 = 3;
pub const MEMORY_BUDGET: u8 = 4;
pub const DEPTH_LIMIT: u8 = 5;
pub const INTERRUPTED: u8 = 6;
/// An engine fault, or a call the engine refused with a `HostError` (`sysexits.h`,
/// `EX_SOFTWARE`).
pub const FAULT: u8 = 70;

/// The seeds of every run: fixed, so that a run is the same run each time (design decision 13).
const SEEDS: Seeds = Seeds {
    hash_key: [0x5e; 16],
    random_seed: [0x11; 32],
};

/// The brand of the `console` object.
const BRAND_CONSOLE: Brand = Brand(1);

/// The messages of the two depth limits that end in a `RangeError` (`interp/budget.rs`,
/// `interp/mod.rs`).
const DEPTH_MESSAGES: [&str; 2] = ["frame_depth exceeded", "reentry_depth exceeded"];

/// What a run runs: a script's text, or a module file's text and the file's canonical path.
pub enum Program {
    Script(String),
    Module { text: String, path: PathBuf },
}

/// The [[HostDefined]] of every module the shell parses: the canonical path of its file, which
/// the loader resolves the module's requests against.
struct ModulePath(PathBuf);

impl HostData for ModulePath {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// The host of a run. Its loader reads the files a module's static imports name and finishes
/// each of those loads inside the hook ([`load`]). The loads of an `import()`, and the generic,
/// timeout and cleanup jobs, are kept and never performed: the shell has no event loop and does
/// not answer a dynamic request.
#[derive(Default)]
pub struct ShellHost {
    jobs: Vec<Job>,
    loads: Vec<LoadRequest>,
    /// The realm of the run, where the loader parses its files and makes its errors.
    realm: Option<Rc<Realm>>,
    /// The module of each canonical path loaded in this run, the root module's included: one
    /// module per file, so a cycle loads each file once. The root module, which the run holds
    /// as a `Module`, keeps every other one alive through the [[LoadedModules]] of its
    /// referrers until the run ends.
    modules: HashMap<PathBuf, ModuleRef>,
}

impl Host for ShellHost {
    fn host_enqueue_generic_job(cx: &mut HookCx<'_, Self>, job: Job) {
        cx.host_mut().jobs.push(job);
    }

    fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Self>, job: Job, _milliseconds: f64) {
        cx.host_mut().jobs.push(job);
    }

    fn host_enqueue_finalization_registry_cleanup_job(cx: &mut HookCx<'_, Self>, job: Job) {
        cx.host_mut().jobs.push(job);
    }

    /// A dynamic request (`import()`) is kept, never finished, so its promise stays pending; a
    /// static one is finished here with the module [`load`] answers. A request the engine hands
    /// back, or one `load` has no answer for (the run ended), is dropped: its graph's promise
    /// stays pending.
    fn host_load_imported_module(cx: &mut HookCx<'_, Self>, request: LoadRequest) {
        if request.is_dynamic() {
            cx.host_mut().loads.push(request);
            return;
        }
        if let Some(result) = load(cx, &request) {
            drop(cx.finish_loading_imported_module(request, result));
        }
    }

    /// The system clock, in nanoseconds since the epoch; before it, negative.
    fn host_system_utc_epoch_nanoseconds(_cx: &mut HookCx<'_, Self>, _global: ObjectRef) -> i128 {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(after) => i128::try_from(after.as_nanos()).unwrap_or(i128::MAX),
            Err(before) => i128::try_from(before.duration().as_nanos()).map_or(i128::MIN, |n| -n),
        }
    }
}

/// The loader's answer to the static request `request` (`#sec-HostLoadImportedModule`): the
/// module of the file its specifier names, a `./` or `../` specifier resolved against the
/// directory of the referring module's file, parsed once a run; or a `TypeError` that names the
/// specifier as written, for a specifier that is not well-formed Unicode, another specifier, a
/// path that is not a regular file, a file that cannot be read and one that is not UTF-8. A
/// file that does not parse answers its first `SyntaxError`, and one that holds more than its
/// length says the `TypeError` of that. The length of a file is charged to the memory budget
/// before it is read: a file longer than the budget has left ends the run in
/// `Terminated(MemoryBudget)` unread. The charge is dropped after the parse and credited at the
/// agent's next charge of host bytes or next sweep. `None` when the engine answered neither
/// (the run ended).
fn load(cx: &mut HookCx<'_, ShellHost>, request: &LoadRequest) -> Option<Result<ModuleRef, Value>> {
    // A lone surrogate names no file a path can spell; a lossy conversion would name another.
    let Ok(specifier) = String::from_utf16(request.specifier()) else {
        let lossy = String::from_utf16_lossy(request.specifier());
        return cannot_load(cx, &lossy, "the specifier is not well-formed Unicode");
    };
    // A static request's referrer is a module the shell parsed, with its path: only another
    // specifier leaves `resolve` without a file.
    let referrer = match request.referrer() {
        Referrer::Module(module) => module_path(cx.module_host_defined(module).ok().flatten()),
        Referrer::Script(_) | Referrer::Realm(_) => None,
    };
    let Some(file) = resolve(referrer.as_deref(), &specifier) else {
        let reason = "the shell loads only a specifier that starts with ./ or ../";
        return cannot_load(cx, &specifier, reason);
    };
    let path = match fs::canonicalize(&file) {
        Ok(path) => path,
        Err(error) => return cannot_load(cx, &specifier, &error.to_string()),
    };
    if let Some(module) = cx.host().modules.get(&path) {
        return Some(Ok(*module));
    }
    // Only a regular file is opened: a FIFO, a device, a directory or a socket could block the
    // run or have no end.
    let length = fs::metadata(&path)
        .map_err(|error| error.to_string())
        .and_then(|metadata| {
            if metadata.is_file() {
                Ok(metadata.len())
            } else {
                Err("not a regular file".to_string())
            }
        });
    let length = match length {
        Ok(length) => length,
        Err(reason) => return cannot_load(cx, &specifier, &reason),
    };
    // Over the budget the run ends (`Terminated(MemoryBudget)`) and the request is dropped.
    let charge = cx.charge_host_bytes(length).ok()?;
    let text = match read_text(&path, length) {
        Ok(text) => text,
        Err(reason) => return cannot_load(cx, &specifier, &reason),
    };
    let realm = realm(cx)?;
    let defined: HostDefined = Rc::new(ModulePath(path.clone()));
    let parsed = cx
        .parse_module(realm, Source::Utf8(&text), Some(defined))
        .ok()?;
    drop(text);
    // A dropped charge is not credited here: its bytes go back to the budget at the agent's
    // next charge of host bytes or after its next sweep (`crates/swell/src/host/host_bytes.rs`),
    // so they count through the parse and until then.
    drop(charge);
    match parsed {
        Parsed::Parsed(module) => {
            cx.host_mut().modules.insert(path, module);
            Some(Ok(module))
        }
        Parsed::Errors(errors) => cx.get(errors.first()?).ok().map(Err),
        Parsed::Terminated(_) => None,
    }
}

/// The text of the regular file `path`, whose length, the bytes charged for it, is `length`.
/// It reads at most one byte more: a file that holds more than its length says (one under
/// `/proc`, whose length is 0, or one that grew after its length was read) is refused, and
/// nothing of what was read is parsed; a file that shrank gives what it still holds. An error
/// is its reason, for the loader's `TypeError`.
fn read_text(path: &Path, length: u64) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(length.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > length {
        return Err("the file is longer than its length says".to_string());
    }
    String::from_utf8(bytes).map_err(|_| "the file is not UTF-8".to_string())
}

/// The path of the module file whose [[HostDefined]] is `host_defined`, when it is a
/// [`ModulePath`].
fn module_path(host_defined: Option<HostDefined>) -> Option<PathBuf> {
    let any: Rc<dyn Any> = host_defined?;
    any.downcast_ref::<ModulePath>().map(|path| path.0.clone())
}

/// The specifier `specifier`, which starts with `./` or `../`, resolved against the directory of
/// the file `referrer`; `None` for another specifier or no referrer file.
fn resolve(referrer: Option<&Path>, specifier: &str) -> Option<PathBuf> {
    if !(specifier.starts_with("./") || specifier.starts_with("../")) {
        return None;
    }
    Some(referrer?.parent()?.join(specifier))
}

/// The realm of the run, as a scoped handle.
fn realm(cx: &mut HookCx<'_, ShellHost>) -> Option<RealmRef> {
    let realm = cx.host().realm.as_ref().map(Rc::clone)?;
    cx.realm_ref(&realm).ok()
}

/// A new `TypeError` whose message names `specifier` and `reason`, as the loader's answer.
fn cannot_load(
    cx: &mut HookCx<'_, ShellHost>,
    specifier: &str,
    reason: &str,
) -> Option<Result<ModuleRef, Value>> {
    let realm = realm(cx)?;
    let message = format!("cannot load \"{specifier}\": {reason}");
    match cx.new_error(realm, ErrorKind::TypeError, &message) {
        Ok(Ok(error)) => Some(Err(Value::Object(error))),
        _ => None,
    }
}

/// Runs `program` with `limits`, then the promise jobs it queued; interrupts the run after
/// `timeout`. Answers the exit status and writes what ended the run to standard error.
pub fn run(program: &Program, limits: Limits, timeout: Option<Duration>) -> u8 {
    let mut agent = match Agent::new(ShellHost::default(), limits, SEEDS) {
        Ok(agent) => agent,
        Err(error) => {
            eprintln!("swell: no agent: {error:?}");
            return FAULT;
        }
    };
    if let Some(timeout) = timeout {
        let interrupt = agent.interrupt_handle();
        thread::spawn(move || {
            thread::sleep(timeout);
            interrupt.interrupt();
        });
    }
    let code = match evaluate(&mut agent, program, &limits) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("swell: the engine refused a call of the shell: {error:?}");
            FAULT
        }
    };
    let _ = std::io::stdout().flush();
    code
}

fn evaluate(
    agent: &mut Agent<ShellHost>,
    program: &Program,
    limits: &Limits,
) -> Result<u8, HostError> {
    let realm = match agent.create_realm(None, None)? {
        Outcome::Normal(realm) => realm,
        Outcome::Throw(_) => {
            eprintln!("swell: creating the realm threw");
            return Ok(FAULT);
        }
        Outcome::Terminated(termination) => return Ok(terminated(termination, limits)),
    };
    let global = agent.global_object(&realm)?;
    match agent.with_cx(&realm, |cx| install(cx, &realm, &global))?? {
        Ok(()) => {}
        Err(Abrupt::Terminated(termination)) => return Ok(terminated(termination, limits)),
        Err(Abrupt::Throw(_)) => {
            eprintln!("swell: defining print and console threw");
            return Ok(FAULT);
        }
    }
    let realm = Rc::new(realm);
    agent.host_mut().realm = Some(Rc::clone(&realm));
    match program {
        Program::Script(text) => run_script(agent, &realm, text, limits),
        Program::Module { text, path } => run_module(agent, &realm, text, path, limits),
    }
}

/// Runs the script `text`, then the promise jobs it queued.
fn run_script(
    agent: &mut Agent<ShellHost>,
    realm: &Realm,
    text: &str,
    limits: &Limits,
) -> Result<u8, HostError> {
    let script = match agent.parse_script(realm, Source::Utf8(text), None)? {
        Parsed::Parsed(script) => script,
        Parsed::Errors(errors) => return parse_errors(agent, &errors),
        Parsed::Terminated(termination) => return Ok(terminated(termination, limits)),
    };
    match agent.evaluate_script(&script)? {
        Outcome::Normal(_) => {}
        Outcome::Throw(thrown) => return uncaught(agent, realm, &thrown),
        Outcome::Terminated(termination) => return Ok(terminated(termination, limits)),
    }
    Ok(checkpoint(agent, limits)?.unwrap_or(NORMAL))
}

/// Runs the module file `text`, whose canonical path is `path`, with the files its static
/// imports name: ParseModule (`#sec-parsemodule`), LoadRequestedModules
/// (`#sec-LoadRequestedModules`), Link (`#sec-moduledeclarationlinking`) and Evaluate
/// (`#sec-moduleevaluation`), the promise of the loading and of the evaluation each read after
/// a checkpoint, which runs the promise jobs of a top-level `await`.
fn run_module(
    agent: &mut Agent<ShellHost>,
    realm: &Realm,
    text: &str,
    path: &Path,
    limits: &Limits,
) -> Result<u8, HostError> {
    let defined: HostDefined = Rc::new(ModulePath(path.to_path_buf()));
    let module = match agent.parse_module(realm, Source::Utf8(text), Some(defined))? {
        Parsed::Parsed(module) => module,
        Parsed::Errors(errors) => return parse_errors(agent, &errors),
        Parsed::Terminated(termination) => return Ok(terminated(termination, limits)),
    };
    let root = agent.with_cx(realm, |cx| cx.module_ref(&module))??;
    agent.host_mut().modules.insert(path.to_path_buf(), root);
    let loading = agent.load_requested_modules(&module, None)?;
    // A defence: the hook finishes every static load or the run ends, so no run of the tests
    // leaves this promise pending.
    let unloaded = "the module's imports did not finish loading";
    if let Some(code) = settled(agent, realm, loading, limits, unloaded)? {
        return Ok(code);
    }
    match agent.link(&module)? {
        Outcome::Normal(()) => {}
        Outcome::Throw(thrown) => return uncaught(agent, realm, &thrown),
        Outcome::Terminated(termination) => return Ok(terminated(termination, limits)),
    }
    let evaluation = agent.evaluate_module(&module)?;
    let unsettled = "the module's evaluation did not settle";
    Ok(settled(agent, realm, evaluation, limits, unsettled)?.unwrap_or(NORMAL))
}

/// The promise `outcome` answered, read after a checkpoint: `None` once it is fulfilled; else
/// the exit status of the run, a rejection's as an uncaught throw, and 1 with the line
/// `pending` while it is still pending.
fn settled(
    agent: &mut Agent<ShellHost>,
    realm: &Realm,
    outcome: Outcome<Root>,
    limits: &Limits,
    pending: &str,
) -> Result<Option<u8>, HostError> {
    let promise = match outcome {
        Outcome::Normal(promise) => promise,
        Outcome::Throw(thrown) => return uncaught(agent, realm, &thrown).map(Some),
        Outcome::Terminated(termination) => return Ok(Some(terminated(termination, limits))),
    };
    if let Some(code) = checkpoint(agent, limits)? {
        return Ok(Some(code));
    }
    match agent.promise_state(&promise)? {
        PromiseState::Fulfilled(_) => Ok(None),
        PromiseState::Rejected(reason) => uncaught(agent, realm, &reason).map(Some),
        PromiseState::Pending => {
            eprintln!("swell: {pending}");
            Ok(Some(THROW))
        }
    }
}

/// Performs the microtask checkpoint: `None` when it ended normally, else the exit status.
fn checkpoint(agent: &mut Agent<ShellHost>, limits: &Limits) -> Result<Option<u8>, HostError> {
    Ok(match agent.perform_microtask_checkpoint()? {
        Outcome::Normal(_) => None,
        Outcome::Throw(_) => Some(FAULT),
        Outcome::Terminated(termination) => Some(terminated(termination, limits)),
    })
}

/// Writes the parse errors; a parse ended by `parser_nesting` is a depth limit, any other a
/// syntax error.
fn parse_errors(agent: &Agent<ShellHost>, errors: &[Root]) -> Result<u8, HostError> {
    let mut code = SYNTAX_ERROR;
    for error in errors {
        let message = match agent.error_summary(error)? {
            Some(summary) => summary.message.map(|m| String::from_utf16_lossy(&m)),
            None => None,
        }
        .unwrap_or_default();
        if matches!(
            message_kind(without_position(&message)),
            MessageKind::Nesting { .. }
        ) {
            code = DEPTH_LIMIT;
        }
        eprintln!("swell: SyntaxError: {message}");
    }
    Ok(code)
}

/// `text` without the ` (<line>:<column>)` the engine writes after the message of a parse error
/// (`crates/swell/src/script.rs`).
fn without_position(text: &str) -> &str {
    let Some((message, position)) = text.rsplit_once(" (") else {
        return text;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let is_position = position
        .strip_suffix(')')
        .and_then(|p| p.split_once(':'))
        .is_some_and(|(line, column)| digits(line) && digits(column));
    if is_position { message } else { text }
}

/// Writes the uncaught throw `thrown`, with where it arose; a `RangeError` of `frame_depth` or
/// `reentry_depth` and the `SyntaxError` of `parser_nesting` are a depth limit, any other throw
/// a throw.
fn uncaught(agent: &mut Agent<ShellHost>, realm: &Realm, thrown: &Root) -> Result<u8, HostError> {
    let site = agent
        .last_entry_error_site()?
        .map(|site| format!(" at {}:{}", site.line, site.column))
        .unwrap_or_default();
    if let Some(summary) = agent.error_summary(thrown)? {
        let message = summary
            .message
            .map(|m| String::from_utf16_lossy(&m))
            .unwrap_or_default();
        eprintln!("swell: uncaught {}: {message}{site}", summary.kind.name());
        // The parse error of `parser_nesting` is a depth limit wherever it ends the run: an
        // imported file's, or one of `eval`.
        let depth = match summary.kind {
            ErrorKind::RangeError => DEPTH_MESSAGES.contains(&message.as_str()),
            ErrorKind::SyntaxError => matches!(
                message_kind(without_position(&message)),
                MessageKind::Nesting { .. }
            ),
            _ => false,
        };
        return Ok(if depth { DEPTH_LIMIT } else { THROW });
    }
    let text = agent.with_cx(realm, |cx| -> Option<String> {
        let value = cx.get(thrown).ok()?;
        let string = cx.to_string(value).ok()?.ok()?;
        cx.to_rust_string_lossy(string).ok()
    })?;
    match text {
        Some(text) => eprintln!("swell: uncaught {text}{site}"),
        None => eprintln!("swell: uncaught value that has no string{site}"),
    }
    Ok(THROW)
}

/// Writes what ended the run and answers its status.
fn terminated(termination: Termination, limits: &Limits) -> u8 {
    match termination {
        Termination::StepBudget => {
            eprintln!(
                "swell: step budget of {} steps spent",
                limits.steps_per_entry
            );
            STEP_BUDGET
        }
        Termination::MemoryBudget => {
            eprintln!(
                "swell: memory budget of {} bytes reached",
                limits.memory_bytes
            );
            MEMORY_BUDGET
        }
        Termination::Interrupted => {
            eprintln!("swell: interrupted");
            INTERRUPTED
        }
        Termination::EngineFault => {
            eprintln!("swell: engine fault");
            FAULT
        }
    }
}

/// Defines `print` and `console` with `console.log`, the same function, on the global object
/// `global` holds.
fn install(
    cx: &mut Cx<'_, ShellHost>,
    realm: &Realm,
    global: &Root,
) -> Result<Completion<()>, HostError> {
    let realm_ref = cx.realm_ref(realm)?;
    let Value::Object(global) = cx.get(global)? else {
        return Err(HostError::Faulted);
    };
    let object_prototype = cx.intrinsic(realm_ref, HostIntrinsic::ObjectPrototype)?;
    let console = match cx.new_host_object(HostObjectSpec {
        prototype: Prototype::Object(object_prototype),
        brand: BRAND_CONSOLE,
        data: None,
        error_kind: None,
        overrides: None,
    })? {
        Ok(console) => console,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    let print = match cx.new_host_function(realm_ref, "print", 0, print_steps, false, None)? {
        Ok(print) => print,
        Err(abrupt) => return Ok(Err(abrupt)),
    };
    for (object, name, value) in [
        (console, "log", Value::Object(print)),
        (global, "print", Value::Object(print)),
        (global, "console", Value::Object(console)),
    ] {
        if let Err(abrupt) = define(cx, object, name, value)? {
            return Ok(Err(abrupt));
        }
    }
    Ok(Ok(()))
}

/// Defines `name` on `object` as a writable, configurable, non-enumerable data property, as the
/// global functions of clause 19 are.
fn define(
    cx: &mut Cx<'_, ShellHost>,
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

/// `print(...args)`: ToString (`#sec-tostring`) of each argument, joined by a space, a newline
/// after them, written to standard output. A write that fails (a closed pipe) is not an error of
/// the script.
fn print_steps(cx: &mut Cx<'_, ShellHost>, call: HostCall<'_>) -> Completion<Value> {
    let mut line = String::new();
    for (index, value) in call.args.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        let string = fault_on_host_error(cx.to_string(*value))??;
        line.push_str(&fault_on_host_error(cx.to_rust_string_lossy(string))?);
    }
    line.push('\n');
    let _ = std::io::stdout().lock().write_all(line.as_bytes());
    Ok(Value::Undefined)
}

/// A host error on a handle the engine gave this host is a broken engine invariant: the run ends
/// in `Terminated(EngineFault)` (`docs/design/host-interface.md`, decision 6).
fn fault_on_host_error<T>(result: Result<T, HostError>) -> Completion<T> {
    result.map_err(|_| Abrupt::Terminated(Termination::EngineFault))
}

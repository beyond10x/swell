//! Determinism (`docs/design/host-interface.md`, decision 19, HOST-133): two agents created
//! with the same limits and seeds, given the same calls with the same arguments by hosts whose
//! hooks answer the same values, make the same hook calls with the same arguments and return
//! the same outcomes. A fixed corpus of slice 1 scripts is run by two agents in one process,
//! their calls interleaved, and by two child processes (this test binary started again with
//! `SWELL_DETERMINISM_CHILD` set); the transcripts of hook calls, host function calls, outcomes,
//! `last_entry_steps()`, `heap_bytes()` and collection reports are compared byte for byte.
//!
//! Epic acceptance item 13 (the same script run twice gives the same steps and value) is held
//! by `scripts::same_script_twice_gives_the_same_steps_and_value`; this extends it to hook
//! calls and to two processes. Run also with the feature `collect-every-safe-point`.
//!
//! HOST-159 holds the same for a fixed corpus of modules ([`MODULE_CORPUS`]), run the same
//! ways: `parse_module`, `load_requested_modules` (twice for a graph the host rejects once),
//! `link`, `evaluate_module` and a checkpoint for each root module, the load hook answering
//! from the corpus inside the hook.
#![cfg(test)]

use crate::support;

use std::rc::Rc;

use support::host::{limits, seeds};
use support::scripted::{Hooks, Scripted};
use support::stack::{TestPath, test_path};
use swell::{
    Abrupt, Agent, Brand, CompileStrings, Completion, Cx, ErrorKind, ErrorSummary, Handled, HookCx,
    HostCall, HostObjectSpec, IsoDateTime, Job, Limits, LoadRequest, Module, ModuleRef, ObjectRef,
    Outcome, Parsed, PromiseState, PropertyKey, Prototype, Realm, RealmRef, Referrer,
    RejectionOperation, Root, Source, StringRef, Termination, TimeZoneIdentifier, Value,
};

/// A host that writes every hook call, provided hooks included, and every call of its host
/// functions into one transcript, and answers each hook with the draft's default; for the
/// module corpus the load hook answers from the graph being run and
/// `host_get_import_meta_properties` with two fixed properties.
#[derive(Default)]
struct Transcript {
    lines: Vec<String>,
    /// The realm the load hook parses in (the module corpus).
    realm: Option<RealmRef>,
    /// The graph of the module corpus being run; `None` for the scripts' corpus.
    graph: Option<&'static Graph>,
    /// The modules of that graph the agent parsed before the load, by specifier.
    kept: Vec<(&'static str, Rc<Module>)>,
    /// The modules of that graph the load hook parsed, by specifier, kept for all the calls
    /// of the graph: a finish recorded each in its referrer, which the host keeps.
    parsed: Vec<(&'static str, ModuleRef)>,
    /// The promise of the graph's load.
    loaded: Option<Root>,
    /// The promise of the graph's evaluation.
    evaluated: Option<Root>,
    /// The calls of the load hook in the running load.
    hook_calls: usize,
    /// The modules of the graph ([`Parse::RefusedOnce`]) the load hook refused once.
    refused: Vec<&'static str>,
    /// The cleanup jobs the hook was given and the driver has not run yet, each with its number.
    jobs: Vec<(u64, Job)>,
    /// How many cleanup jobs the hook was given in all: the number of the next one.
    enqueued: u64,
}

impl Transcript {
    fn hook(cx_host: &mut Transcript, line: String) {
        cx_host.lines.push(format!("hook {line}"));
    }
}

/// A value as the transcript writes it, with no handle's identity: a primitive by its value
/// (a String in quotes, from `string`), an error by its kind and message (`summary`), any
/// other object, a Symbol and a BigInt by a fixed word.
fn words(value: Value, summary: Option<ErrorSummary>, string: Option<String>) -> String {
    match value {
        Value::Undefined => "undefined".to_string(),
        Value::Null => "null".to_string(),
        Value::Boolean(boolean) => boolean.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(_) => format!("{:?}", string.unwrap_or_default()),
        Value::Symbol(_) => "symbol".to_string(),
        Value::BigInt(_) => "bigint".to_string(),
        Value::Object(_) => match summary {
            Some(ErrorSummary {
                kind,
                message: Some(message),
            }) => format!("{kind:?} {}", String::from_utf16_lossy(&message)),
            Some(ErrorSummary {
                kind,
                message: None,
            }) => format!("{kind:?}"),
            None => "object".to_string(),
        },
    }
}

/// [`words`] of `value`, read on a hook's context.
fn hook_words(cx: &HookCx<'_, Scripted>, value: Value) -> String {
    let summary = cx.error_summary(value).ok().flatten();
    let string = match value {
        Value::String(string) => cx.to_rust_string_lossy(string).ok(),
        _ => None,
    };
    words(value, summary, string)
}

/// [`words`] of `value`, read on a host function's context.
fn cx_words(cx: &Cx<'_, Scripted>, value: Value) -> String {
    let summary = cx.error_summary(value).ok().flatten();
    let string = match value {
        Value::String(string) => cx.to_rust_string_lossy(string).ok(),
        _ => None,
    };
    words(value, summary, string)
}

/// A completion that is not normal, as the transcript writes it: `throw` and the thrown
/// value's [`words`], or `terminated` and the termination.
fn abrupt_words(cx: &Cx<'_, Scripted>, abrupt: Abrupt) -> String {
    match abrupt {
        Abrupt::Throw(value) => format!("throw {}", cx_words(cx, value)),
        Abrupt::Terminated(termination) => format!("terminated {termination:?}"),
    }
}

fn host_ensure_can_compile_strings(
    cx: &mut Cx<'_, Scripted>,
    request: &CompileStrings<'_>,
) -> Completion<()> {
    let kind = request.compilation_type;
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_ensure_can_compile_strings {kind:?}"),
    );
    Ok(())
}

fn host_get_code_for_eval(cx: &mut HookCx<'_, Scripted>, _arg: ObjectRef) -> Option<StringRef> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "host_get_code_for_eval".to_string(),
    );
    None
}

fn host_ensure_can_add_private_element(
    cx: &mut HookCx<'_, Scripted>,
    _obj: ObjectRef,
) -> Completion<()> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "host_ensure_can_add_private_element".to_string(),
    );
    Ok(())
}

fn host_has_source_text_available(cx: &mut HookCx<'_, Scripted>, _func: ObjectRef) -> bool {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "host_has_source_text_available".to_string(),
    );
    true
}

fn host_make_job_callback(
    cx: &mut HookCx<'_, Scripted>,
    _callback: ObjectRef,
) -> Option<swell::HostDefined> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "host_make_job_callback".to_string(),
    );
    None
}

fn host_call_job_callback(
    cx: &mut Cx<'_, Scripted>,
    callback: ObjectRef,
    _host_defined: Option<&swell::HostDefined>,
    this: Value,
    args: &[Value],
) -> Completion<Value> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_call_job_callback {}", args.len()),
    );
    let result = cx
        .call(Value::Object(callback), this, args)
        .unwrap_or(Err(Abrupt::Terminated(Termination::EngineFault)));
    let shown = match result {
        Ok(value) => format!("normal {}", cx_words(cx, value)),
        Err(abrupt) => abrupt_words(cx, abrupt),
    };
    cx.host_mut()
        .state_mut::<Transcript>()
        .lines
        .push(format!("host_call_job_callback answered {shown}"));
    result
}

fn host_enqueue_promise_job(cx: &mut HookCx<'_, Scripted>, realm: Option<RealmRef>) {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_enqueue_promise_job {}", realm.is_some()),
    );
}

fn host_prepare_to_run_job(cx: &mut HookCx<'_, Scripted>, _realm: RealmRef) {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "host_prepare_to_run_job".to_string(),
    );
}

fn host_clean_up_after_job(
    cx: &mut HookCx<'_, Scripted>,
    _realm: Option<RealmRef>,
    result: Result<(), Value>,
) {
    let shown = match result {
        Ok(()) => "normal".to_string(),
        Err(value) => format!("throw {}", hook_words(cx, value)),
    };
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_clean_up_after_job {shown}"),
    );
}

fn host_enqueue_generic_job(cx: &mut HookCx<'_, Scripted>, job: Job) {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_enqueue_generic_job {:?}", job.kind()),
    );
}

fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Scripted>, job: Job, milliseconds: f64) {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_enqueue_timeout_job {:?} {milliseconds}", job.kind()),
    );
}

/// Keeps the job, in the order the hook is called, and writes its kind and its number: the
/// driver ([`run_item`]) runs the kept jobs in that order after the collection that made them.
fn host_enqueue_finalization_registry_cleanup_job(cx: &mut HookCx<'_, Scripted>, job: Job) {
    let host = cx.host_mut().state_mut::<Transcript>();
    let number = host.enqueued;
    host.enqueued += 1;
    Transcript::hook(
        host,
        format!(
            "host_enqueue_finalization_registry_cleanup_job {:?} job {number}",
            job.kind()
        ),
    );
    host.jobs.push((number, job));
}

/// HostPromiseRejectionTracker: writes the operation, the promise's state and what it settled
/// with ([`words`]).
fn host_promise_rejection_tracker(
    cx: &mut HookCx<'_, Scripted>,
    promise: ObjectRef,
    operation: RejectionOperation,
) {
    let state = cx
        .root(Value::Object(promise))
        .and_then(|promise| cx.promise_state(&promise));
    let shown = match state {
        Ok(PromiseState::Pending) => "pending".to_string(),
        Ok(PromiseState::Fulfilled(value)) => match cx.get(&value) {
            Ok(value) => format!("fulfilled {}", hook_words(cx, value)),
            Err(error) => format!("fulfilled, get answered {error:?}"),
        },
        Ok(PromiseState::Rejected(reason)) => match cx.get(&reason) {
            Ok(reason) => format!("rejected {}", hook_words(cx, reason)),
            Err(error) => format!("rejected, get answered {error:?}"),
        },
        Err(error) => format!("promise_state answered {error:?}"),
    };
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_promise_rejection_tracker {operation:?} {shown}"),
    );
}

/// The specifier of a module of the graph being run, which the host kept or the load hook
/// parsed.
fn module_name(cx: &HookCx<'_, Scripted>, module: ModuleRef) -> String {
    let state = cx.host().state::<Transcript>();
    let kept = state
        .kept
        .iter()
        .find(|(_, kept)| cx.module_ref(kept).ok() == Some(module))
        .map(|&(name, _)| name);
    let parsed = state
        .parsed
        .iter()
        .find(|(_, parsed)| *parsed == module)
        .map(|&(name, _)| name);
    kept.or(parsed)
        .unwrap_or("a module the host does not know")
        .to_string()
}

/// What the load hook finishes a request for `specifier` with: the module the host kept, or
/// the one parsed in this hook or an earlier call of the graph's load, else one parsed now on
/// the hook's context and written to the transcript; for a module the host refuses once
/// ([`Parse::RefusedOnce`]), at its first request a `TypeError` the host makes. `None`
/// outside a graph of the module corpus, and when the engine answers no module and no value
/// to finish with, which is written to the transcript.
fn corpus_answer(
    cx: &mut HookCx<'_, Scripted>,
    specifier: &str,
) -> Option<Result<ModuleRef, Value>> {
    let state = cx.host().state::<Transcript>();
    let graph = state.graph?;
    let Some(&(name, when, source)) = graph.modules.iter().find(|(name, ..)| *name == specifier)
    else {
        write_hook_line(cx, format!("the module corpus has no module {specifier}"));
        return None;
    };
    if when == Parse::Before {
        let kept = state
            .kept
            .iter()
            .find(|(kept, _)| *kept == name)
            .map(|(_, module)| Rc::clone(module));
        let module = kept.map(|kept| cx.module_ref(&kept));
        return match module {
            Some(Ok(module)) => Some(Ok(module)),
            Some(Err(error)) => {
                write_hook_line(cx, format!("module_ref {name} answered {error:?}"));
                None
            }
            None => {
                write_hook_line(cx, format!("the host keeps no module {name}"));
                None
            }
        };
    }
    if let Some(&(_, module)) = state.parsed.iter().find(|(parsed, _)| *parsed == name) {
        return Some(Ok(module));
    }
    let realm = state.realm?;
    if when == Parse::RefusedOnce && !state.refused.contains(&name) {
        let message = format!("the host refuses {name} once");
        let error = cx.new_error(realm, ErrorKind::TypeError, &message);
        let state = cx.host_mut().state_mut::<Transcript>();
        state.refused.push(name);
        state.lines.push(format!("refuse {name}"));
        return match error {
            Ok(Ok(error)) => Some(Err(Value::Object(error))),
            Ok(Err(Abrupt::Throw(value))) => Some(Err(value)),
            Ok(Err(Abrupt::Terminated(termination))) => {
                write_hook_line(cx, format!("new_error answered {termination:?}"));
                None
            }
            Err(error) => {
                write_hook_line(cx, format!("new_error answered {error:?}"));
                None
            }
        };
    }
    let parsed = if name.ends_with(".json") {
        match cx.parse_json_module(realm, Source::Utf8(source)) {
            Ok(Ok(module)) => Ok(module),
            Ok(Err(Abrupt::Throw(value))) => Err(format!("throw {}", hook_words(cx, value))),
            Ok(Err(Abrupt::Terminated(termination))) => Err(format!("terminated {termination:?}")),
            Err(error) => Err(format!("error {error:?}")),
        }
    } else {
        match cx.parse_module(realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(module)) => Ok(module),
            Ok(Parsed::Errors(errors)) => Err(format!("errors {}", errors.len())),
            Ok(Parsed::Terminated(termination)) => Err(format!("terminated {termination:?}")),
            Err(error) => Err(format!("error {error:?}")),
        }
    };
    let state = cx.host_mut().state_mut::<Transcript>();
    match parsed {
        Ok(module) => {
            state.parsed.push((name, module));
            state.lines.push(format!("parse in the hook {name}"));
            Some(Ok(module))
        }
        Err(shown) => {
            state
                .lines
                .push(format!("parse in the hook {name}: {shown}"));
            None
        }
    }
}

/// Add `line` to the transcript from a hook.
fn write_hook_line(cx: &mut HookCx<'_, Scripted>, line: String) {
    cx.host_mut().state_mut::<Transcript>().lines.push(line);
}

/// HostLoadImportedModule: writes the specifier, the attributes and the referrer; in a graph
/// of the module corpus it finishes the request inside the hook with the answer of the corpus
/// ([`corpus_answer`]) and writes what the finish answered and, for a module, its status
/// after it.
fn host_load_imported_module(cx: &mut HookCx<'_, Scripted>, request: LoadRequest) {
    let specifier = String::from_utf16_lossy(request.specifier());
    let attributes: Vec<String> = request
        .attributes()
        .iter()
        .map(|attribute| {
            format!(
                "{}: {}",
                String::from_utf16_lossy(&attribute.key),
                String::from_utf16_lossy(&attribute.value)
            )
        })
        .collect();
    let referrer = match request.referrer() {
        Referrer::Module(module) => module_name(cx, module),
        Referrer::Script(_) => "a script".to_string(),
        Referrer::Realm(_) => "a realm".to_string(),
    };
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!(
            "host_load_imported_module {specifier:?} [{}] from {referrer}",
            attributes.join(", ")
        ),
    );
    cx.host_mut().state_mut::<Transcript>().hook_calls += 1;
    let Some(answer) = corpus_answer(cx, &specifier) else {
        return;
    };
    let finished = cx.finish_loading_imported_module(request, answer);
    let finished = match finished {
        Ok(Ok(())) => "normal".to_string(),
        Ok(Err(Abrupt::Throw(value))) => format!("throw {}", hook_words(cx, value)),
        Ok(Err(Abrupt::Terminated(termination))) => format!("terminated {termination:?}"),
        Err(error) => format!("refused {:?}", error.error),
    };
    let status = match answer {
        Ok(module) => match cx.module_status(module) {
            Ok(status) => format!("{status:?}"),
            Err(error) => format!("module_status answered {error:?}"),
        },
        Err(value) => format!("finished with {}", hook_words(cx, value)),
    };
    write_hook_line(cx, format!("finish {specifier}: {finished}; {status}"));
}

/// HostGetImportMetaProperties: writes the module and answers two fixed properties, `host`
/// with the Number 159 and `url` with the module's specifier, in that order.
fn host_get_import_meta_properties(
    cx: &mut HookCx<'_, Scripted>,
    module: ModuleRef,
) -> Completion<Vec<(PropertyKey, Value)>> {
    let name = module_name(cx, module);
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_get_import_meta_properties {name}"),
    );
    let host = cx.new_string("host")?;
    let url = cx.new_string("url")?;
    let value = cx.new_string(&name)?;
    Ok(vec![
        (PropertyKey::String(host), Value::Number(159.0)),
        (PropertyKey::String(url), Value::String(value)),
    ])
}

fn host_finalize_import_meta(
    cx: &mut HookCx<'_, Scripted>,
    _import_meta: ObjectRef,
    module: ModuleRef,
) {
    let name = module_name(cx, module);
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_finalize_import_meta {name}"),
    );
}

fn host_resize_array_buffer(
    cx: &mut HookCx<'_, Scripted>,
    _buffer: ObjectRef,
    new_byte_length: u64,
) -> Completion<Handled> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_resize_array_buffer {new_byte_length}"),
    );
    Ok(Handled::Unhandled)
}

fn host_grow_shared_array_buffer(
    cx: &mut HookCx<'_, Scripted>,
    _buffer: ObjectRef,
    new_byte_length: u64,
) -> Completion<Handled> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("host_grow_shared_array_buffer {new_byte_length}"),
    );
    Ok(Handled::Unhandled)
}

fn host_system_utc_epoch_nanoseconds(cx: &mut HookCx<'_, Scripted>, _global: ObjectRef) -> i128 {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "host_system_utc_epoch_nanoseconds".to_string(),
    );
    1_700_000_000_000_000_000
}

fn system_time_zone_identifier(cx: &mut HookCx<'_, Scripted>) -> String {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "system_time_zone_identifier".to_string(),
    );
    "UTC".to_string()
}

fn get_named_time_zone_offset_nanoseconds(
    cx: &mut HookCx<'_, Scripted>,
    id: &str,
    epoch_ns: i128,
) -> i128 {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("get_named_time_zone_offset_nanoseconds {id} {epoch_ns}"),
    );
    0
}

fn get_named_time_zone_epoch_nanoseconds(
    cx: &mut HookCx<'_, Scripted>,
    id: &str,
    local: IsoDateTime,
) -> Vec<i128> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        format!("get_named_time_zone_epoch_nanoseconds {id} {local:?}"),
    );
    Vec::new()
}

fn available_named_time_zone_identifiers(cx: &mut HookCx<'_, Scripted>) -> Vec<TimeZoneIdentifier> {
    Transcript::hook(
        cx.host_mut().state_mut::<Transcript>(),
        "available_named_time_zone_identifiers".to_string(),
    );
    Vec::new()
}

/// The hooks of the tests of this module, given to the scripted host with the state
/// [`Transcript`] (`support/scripted.rs`).
const HOOKS: Hooks = Hooks {
    host_ensure_can_compile_strings,
    host_get_code_for_eval,
    host_ensure_can_add_private_element,
    host_has_source_text_available,
    host_make_job_callback,
    host_call_job_callback,
    host_enqueue_promise_job,
    host_prepare_to_run_job,
    host_clean_up_after_job,
    host_enqueue_generic_job,
    host_enqueue_timeout_job,
    host_enqueue_finalization_registry_cleanup_job,
    host_promise_rejection_tracker,
    host_load_imported_module,
    host_get_import_meta_properties,
    host_finalize_import_meta,
    host_resize_array_buffer,
    host_grow_shared_array_buffer,
    host_system_utc_epoch_nanoseconds,
    system_time_zone_identifier,
    get_named_time_zone_offset_nanoseconds,
    get_named_time_zone_epoch_nanoseconds,
    available_named_time_zone_identifiers,
};

/// A value as text, through ToString for a primitive (Number to String conversions included)
/// and by `typeof`-like kind for an object; a String in quotes.
fn text(cx: &mut Cx<'_, Scripted>, value: Value) -> String {
    match value {
        Value::Object(_) => "object".to_string(),
        Value::String(string) => format!("{:?}", cx.to_utf16(string).unwrap()),
        Value::Symbol(_) => "symbol".to_string(),
        other => match cx.to_string(other).unwrap() {
            Ok(string) => cx.to_rust_string_lossy(string).unwrap(),
            Err(abrupt) => abrupt_words(cx, abrupt),
        },
    }
}

/// The host function `print`: writes its arguments, each as ToString gives it (a throw of
/// ToString written as such), and answers its argument count.
fn print(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let mut line = String::from("print");
    for &arg in call.args {
        let string = cx.to_string(arg).unwrap()?;
        let shown = cx.to_rust_string_lossy(string).unwrap();
        line.push(' ');
        line.push_str(&shown);
    }
    cx.host_mut().state_mut::<Transcript>().lines.push(line);
    Ok(Value::Number(call.args.len() as f64))
}

/// The host function `callBack`: calls its first argument with the rest, from Rust (a
/// re-entry), and writes what it answered.
fn call_back(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let (function, rest) = match call.args.split_first() {
        Some((&function, rest)) => (function, rest),
        None => (Value::Undefined, &[][..]),
    };
    let answer = cx.call(function, Value::Undefined, rest).unwrap();
    let shown = match answer {
        Ok(value) => format!("callBack normal {}", text(cx, value)),
        Err(Abrupt::Throw(value)) => format!("callBack throw {}", text(cx, value)),
        Err(Abrupt::Terminated(termination)) => format!("callBack terminated {termination:?}"),
    };
    cx.host_mut().state_mut::<Transcript>().lines.push(shown);
    answer
}

/// The script of the corpus that fills an Array in a loop and maps it: 50 elements (1,794
/// steps); 5 with the feature `collect-every-safe-point`, where 50 would not end within that
/// mode's step budget ([`corpus_limits`]).
const SQUARES: &str = if cfg!(feature = "collect-every-safe-point") {
    "var a = []; for (var i = 0; i < 5; i++) a.push(i * i); print(a.map(function (x) { return x % 7; }).join(''));"
} else {
    "var a = []; for (var i = 0; i < 50; i++) a.push(i * i); print(a.map(function (x) { return x % 7; }).join(''));"
};

/// The script that drops the host's pins, the item before the two [`WEAK_ENTRIES`]: the driver's
/// collection after it frees them, so that the arena of objects has their slots for the entries
/// ([`entries_fit`] reads that the room is enough).
const RELEASE_PINS: &str = "pin = null;";

/// The two scripts of the corpus about weak references, and the number of objects the first
/// makes: 50 (2,235 steps of the first script, 1,314 of the second, in an entry of 40,000); 2
/// with the feature `collect-every-safe-point` (219 and 210 steps of the 300 an entry has
/// there, [`corpus_limits`]).
///
/// The first makes that many objects, holds each with a `WeakRef` and registers it in a
/// `FinalizationRegistry` with a held value (its number), makes a Symbol and registers it the
/// same way, holds an object and registers it with an unregister token, drops all but that
/// object, and prints what `unregister` answers for the token that was registered (`true`, then
/// `false` for the same token again) and for one that was not (`false`). The driver
/// ([`run_item`]) then clears the kept list with a checkpoint, as a host does after a task,
/// collects, and runs the cleanup job the collection made: the callback prints each held value.
/// The second prints what `unregister` answers for a token on a registry that holds no cell
/// (`false`), what `deref()` answers for each of those `WeakRef`s after that collection (`gone`
/// for a dropped target, its `typeof` for a kept one), and registers a cell in the first
/// registry and two in a registry of its own, whose targets nothing holds, besides a cell for a
/// Symbol that a global holds, which has a `WeakRef` too: the driver's collection empties the
/// three cells, so that two cleanup jobs are kept in one item and run, and the callback of the
/// registry of its own writes what `deref()` answers for the Symbol's `WeakRef` (`symbol`), so
/// that a live Symbol is read after a collection, as a target and as a cell (it is not cleaned
/// up).
macro_rules! weak_entries {
    ($objects:literal) => {
        (
            $objects,
            concat!(
                "var wrs = [], kept = {}, tok = {}; var fa = new FinalizationRegistry(function (held) { print('cleanup', held); }); (function () { for (var i = 0; i < ",
                $objects,
                "; i++) { var o = {}; wrs.push(new WeakRef(o)); fa.register(o, i); } var s = Symbol('dropped'); wrs.push(new WeakRef(s)); fa.register(s, 'sym'); wrs.push(new WeakRef(kept)); fa.register(kept, 'kept', tok); })(); print('unregister', fa.unregister(tok), fa.unregister(tok), fa.unregister({}));"
            ),
            "var wl, live = Symbol('live'); wl = new WeakRef(live); var fb = new FinalizationRegistry(function (held) { print('cleanup', held, typeof wl.deref()); }); print('unregister empty', fb.unregister(tok)); print('deref', wrs.map(function (w) { var v = w.deref(); return v === undefined ? 'gone' : typeof v; }).join()); (function () { fa.register({}, 'a-late'); fb.register({}, 'b0'); fb.register(Symbol('b1'), 'b1'); fa.register(live, 'live'); })();",
        )
    };
}

/// [`weak_entries`] at the size of the mode: the objects of the first script, the first script
/// and the second.
const WEAK_ENTRIES: (usize, &str, &str) = if cfg!(feature = "collect-every-safe-point") {
    weak_entries!(2)
} else {
    weak_entries!(50)
};

/// The corpus: slice 1 scripts over the interpreter, the builtins, the budgets and the bounds,
/// and the host functions above; each is run in this order in one agent, so that later scripts
/// see what earlier ones left. The last three are [`RELEASE_PINS`] and the two
/// [`WEAK_ENTRIES`]: they come after the loop that keeps its objects, so that the probe of
/// [`keeping_loop_budget`] does not run them and the budget and the free slots it finds are what
/// the scripts before them left; [`entries_fit`] runs them in a probe of their own.
const CORPUS: &[&str] = &[
    "1 + 1;",
    "var o = { b: 1, a: 2, 10: 3, 2: 4 }; o.c = 5; delete o.b; var keys = []; for (var k in o) keys.push(k); print(keys.join());",
    "print(0.1 + 0.2, 1e21, 1 / 3, -0, 0 / 0, 1 / 0, 123456789012345680000, 5e-7, 2 / 3 * 1e300 * 1e10);",
    "print(Math.max(1, 3, 2), Math.max(), Math.max(NaN, 1), Math.max(-0, 0));",
    "print(Object.getOwnPropertyNames({ z: 1, y: 2, 1: 0, 0: 0 }).join(), Object.getOwnPropertyNames([1, 2]).join());",
    "print(JSON.stringify({ a: [1, 'x', null, true], b: { c: undefined, d: 1.5 } }, null, 2));",
    "print(JSON.stringify({ a: 1, b: 2 }, function (k, v) { return typeof v === 'number' ? v + 1 : v; }));",
    "var fib = function (n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }; print(fib(15));",
    "function counter() { var c = 0; return function () { return ++c; }; } var next = counter(); next(); next(); print(next());",
    SQUARES,
    "print('hello world'.indexOf('o'), 'hello'.indexOf('z'), String(12.5), String(true));",
    "function P(x) { this.x = x; } var B = P.bind(null, 7); var p = new B(); print(p.x, p instanceof P, p instanceof B);",
    "print(callBack(function (a, b) { return a + b; }, 2, 3));",
    "callBack(function () { throw new TypeError('from the callback'); });",
    "try { null.x; } catch (e) { print(e.name, e.message); }",
    "var f; try { while (true) {} } finally { f = 1; }",
    "print(f);",
    "function deep() { deep(); } deep();",
    "var s = 'x'; while (true) s = s + s;",
    "var h = []; while (true) h.push({ a: h.length });",
    "h = undefined; print(typeof h);",
    "var 1;",
    "throw { toString: function () { return 'thrown'; } };",
    "Object.defineProperty(this, 'fixed', { value: 1, writable: false }); fixed = 2; print(fixed);",
    "'use strict'; var r; try { undefined_variable = 1; } catch (e) { r = e.name; } print(r);",
    "print([1, [2, [3, [4]]]].join(';'), Array.isArray([]), Array.isArray({}));",
    "var e = new RangeError('r'); print(e.toString(), Object.prototype.toString.call(e), Object.prototype.toString.call([]));",
    RELEASE_PINS,
    WEAK_ENTRIES.1,
    WEAK_ENTRIES.2,
];

/// The index of the first of the two [`WEAK_ENTRIES`] in [`CORPUS`], the items that [`run_item`]
/// follows with a microtask checkpoint.
const FIRST_WEAK_ENTRY: usize = CORPUS.len() - 2;

/// The limits of the corpus but its memory budget, which [`corpus_setup`] finds: small enough
/// that the endless scripts reach their budgets fast (`fib(15)` takes about 27,000 steps). In
/// the default mode they are 40,000 steps per entry, a `frame_depth` of 200 and a
/// `string_length` of 4,096, in the gate and in the lane `slow` (`SWELL_FULL_COUNTS=1`) alike.
/// With the feature `collect-every-safe-point` they are 300 steps per entry, a `frame_depth` of
/// 30 and a `string_length` of 100, and [`SQUARES`] fills 5 elements: every step collects and
/// this process runs the corpus twice and most of it once more in the probe of
/// [`keeping_loop_budget`], while a child runs it beside. With 10,000 steps the test was
/// terminated at 60 s in that mode, at a load of 100 to 110 on 17 cores (cargo-nextest); with
/// 2,000 steps, a `string_length` of 256 and 50 elements it took 6.2 s alone in the test
/// profile (opt-level 0) on 2026-11-27, the corpus 8,100 steps a run, of them 5,794 in
/// `fib(15)`, `while (true) {}` and [`SQUARES`] and 598 in the doubling String. Every script
/// that ended normally there still does, the longest the 148 steps of the `for`-`in`, and each
/// endless one still ends at its budget. The memory budget here is the test limits' own, wide
/// enough that nothing the corpus does is refused; the probes of [`corpus_setup`] run under it.
fn corpus_limits() -> Limits {
    let mut limits = limits();
    limits.steps_per_entry = 40_000;
    limits.frame_depth = 200;
    limits.reentry_depth = 20;
    limits.string_length = 1 << 12;
    if cfg!(feature = "collect-every-safe-point") {
        limits.steps_per_entry = 300;
        limits.frame_depth = 30;
        limits.string_length = 100;
    }
    limits
}

/// The slots of the arena of objects a corpus agent has free when the corpus starts: 48; 22
/// with the feature `collect-every-safe-point`. More than the scripts before the loop that
/// keeps its objects hold at once (with the collector at every safe point they hold the dozen
/// objects they keep in globals and the few a statement makes, 15 on 2026-11-27, when 48 left
/// the loop 33 iterations to the growth; were it fewer, they would take the growth, and
/// [`keeping_loop_budget`] would find none in the loop and fail), and few enough that the loop,
/// which keeps one object per iteration at about 17 steps, fills them within half of the steps
/// it has (40,000; 300 with that collector, where 22 leave it about 7 iterations).
const FREE_OBJECT_SLOTS: u64 = if cfg!(feature = "collect-every-safe-point") {
    22
} else {
    48
};

/// The least rise of `heap_bytes()` that one kept object cannot make by itself: 2 KiB. An
/// object of [`pin_objects`] or `{ a: h.length }` is charged its record's property table, and an
/// element of `h` 16 bytes; an arena of objects that grows is charged its new slots, at least 16
/// of 212 bytes, and from a realm on 54,272 bytes or more.
const DOUBLING_FLOOR: u64 = 2 * 1024;

/// The room the budget leaves above the charge the corpus returns to between its scripts, at the
/// least: 128 KiB in the default mode, where `deep()` reaches `frame_depth` 200 only with about
/// 84 KiB (a budget of 256,924 bytes over a realm's charge of 172,603 on `cc41ae6`); 40 KiB with
/// the collector at every safe point, where its 30 frames take less than that and the nested
/// `join` needs more than 20,000 bytes.
const LEAST_ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    40 * 1024
} else {
    128 * 1024
};

/// The room the script after the loop that keeps its objects, `h = undefined; print(typeof
/// h);`, needs while `h` still holds them: 8 KiB, more than twice what a parse and run of a
/// script of its size takes (the script `1` needs 2,228 bytes, `tests/termination.rs`).
const ROOM_AFTER_THE_LOOP: u64 = 8 * 1024;

/// The variable that hands the setup of this process to a child: `<memory_bytes> <pins>`.
const SETUP: &str = "SWELL_DETERMINISM_SETUP";

/// What every corpus agent of a run is made with: [`corpus_limits`] with the memory budget
/// [`corpus_setup`] found, and the number of objects its host keeps before the corpus starts.
#[derive(Clone, Copy)]
struct CorpusSetup {
    limits: Limits,
    pins: u64,
}

/// The setup of the corpus agents of this run, from readings the test makes itself. A child
/// takes its parent's (the variable [`SETUP`]), so that every agent of the run has the same.
///
/// Why it is measured: the outcome `MemoryBudget` comes from the loop that keeps its objects
/// (`var h = []; while (true) h.push({ a: h.length });`), and the budget must refuse a growth of
/// the arena of objects in that loop, large enough that the refusal leaves room for the next
/// script, while every other script runs as it would with no budget. Where that growth falls
/// moves with every object a realm gains: measured on 2026-11-24 with the collector at every
/// safe point and the budget as the realm's charge plus 64 KiB, the realm charged 214,160 bytes
/// with 256 slots of objects, and the loop's growth to 512 slots (54,272 bytes, from 234,764 to
/// 236,197 bytes) was refused 8,811 to 10,244 bytes short; with the 11 functions of
/// `story:math-constants-and-exact-functions` the realm charged 219,907, the fifth script took
/// that growth at 229,241 with 2,459 bytes to spare, and every script after it was refused its
/// parse: the loop never reached the budget, and the corpus lost `StepBudget`, `frame_depth`
/// and `errors 1`.
///
/// How it is measured, in probe agents under [`corpus_limits`]:
/// 1. The free slots ([`pins_leaving_free_slots`]): the host keeps one object at a time until
///    the arena grows, and once more if fewer than [`FREE_OBJECT_SLOTS`] were free; `pins` is
///    the number of objects that leaves exactly that many free. Every corpus agent keeps that
///    many, so the loop meets a growth of the arena after about the same number of objects
///    whatever the realm holds. On 2026-11-24, in both modes, `pins` was 224 at the realm of
///    `76aa4fc`, 213 with the 11 functions of that story, and 201 with its `Math` table installed
///    a second time.
/// 2. The budget ([`keeping_loop_budget`]): the scripts before the loop, then the loop one
///    iteration per entry for at most half of `steps_per_entry`; the largest rise of
///    `heap_bytes()` in one iteration is a growth of an arena, and the budget is the reading
///    before it plus half the rise. Until a charge is refused a budget changes nothing an agent
///    does, so the loop of the corpus reaches the same reading, give or take the few hundred
///    bytes of the probe's scripts, and is refused that growth with about half of it left. On
///    2026-11-24 with the collector at every safe point and the realm of that story: 213 pins,
///    the arena's growth from 512 to 1,024 slots (109,280 bytes) at 377,284, a budget of
///    431,924.
///
/// 3. The room of the entries ([`entries_fit`]): a probe agent runs the whole corpus under that
///    budget and those pins, and the last three items, which drop the pins and make the weak
///    references, must end normally. When they do not (the arena of objects has fewer free
///    slots than they need, which happens at a size of the realm where the slots free at the
///    start are few: 400 functions, 2 pins in the collect mode), the probes run again with a
///    `reserve` of 64, 128, ... 2,048 slots more that the pins give once dropped
///    ([`pins_leaving_free_slots`]); at the sizes of the lane the first try ends them normally
///    and nothing changes. The room is read, never fitted to a size of the realm.
///
/// What it costs: the pins are made by the host, with no safe point ([`pin_objects`]), and
/// marking them adds little (one run of the corpus in the collect mode took 1.6 CPU seconds
/// with 213 pins and without); the second probe runs 19 of the 29 scripts of the corpus, the
/// costly ones among them (the entries come after the loop and the third probe runs all of
/// them once).
/// On 2026-11-24 the test took 6.1 CPU seconds in the collect mode at
/// the realm of `76aa4fc` and 6.4 to 6.9 at that story's, against 3.4 to 4.0 for the test of
/// `76aa4fc` at its realm (a budget of the realm's charge plus a constant, and no probe).
fn corpus_setup() -> CorpusSetup {
    let mut limits = corpus_limits();
    if let Some(passed) = std::env::var_os(SETUP) {
        let passed = passed.to_string_lossy().into_owned();
        let mut words = passed.split(' ').map(|word| word.parse::<u64>().unwrap());
        limits.memory_bytes = words.next().unwrap();
        let pins = words.next().unwrap();
        return CorpusSetup { limits, pins };
    }
    let mut reserve = 0;
    loop {
        let mut limits = limits;
        let pins = pins_leaving_free_slots(limits, reserve);
        limits.memory_bytes = keeping_loop_budget(CorpusSetup { limits, pins });
        let setup = CorpusSetup { limits, pins };
        if entries_fit(setup) {
            return setup;
        }
        assert!(
            reserve < 2048,
            "the three last items of the corpus do not end normally with {pins} kept objects"
        );
        reserve = (reserve * 2).max(64);
    }
}

/// How many objects the host of a corpus agent keeps so that [`FREE_OBJECT_SLOTS`] slots of the
/// arena of objects are free when the corpus starts, and the pins, once dropped, give at least
/// `reserve` slots more, read in a probe agent: [`pin_objects`] keeps one object per call; the
/// call that raises `heap_bytes()` by more than [`DOUBLING_FLOOR`] grew the arena, so the
/// objects before it filled it, and the first such count of at least [`FREE_OBJECT_SLOTS`] and
/// `reserve` together, less [`FREE_OBJECT_SLOTS`], is the answer. With a `reserve` of 0 that is
/// the slots free at the start, less [`FREE_OBJECT_SLOTS`], or the slots of the arena after its
/// next growth when fewer than [`FREE_OBJECT_SLOTS`] were free.
fn pins_leaving_free_slots(limits: Limits, reserve: u64) -> u64 {
    let (mut agent, realm) = corpus_agent_with(CorpusSetup { limits, pins: 0 });
    let roots = PinRoots::new(&mut agent, &realm);
    let mut before = agent.heap_bytes().unwrap();
    for kept in 1..=1_u64 << 17 {
        pin_objects(&mut agent, &realm, &roots, 1);
        let after = agent.heap_bytes().unwrap();
        // The kept objects before this one filled the arena.
        let filled = kept - 1;
        if after.saturating_sub(before) > DOUBLING_FLOOR && filled >= FREE_OBJECT_SLOTS + reserve {
            return filled - FREE_OBJECT_SLOTS;
        }
        before = after;
    }
    panic!("no growth of the arena of objects in 131,072 objects");
}

/// Whether the three last items of the corpus ([`RELEASE_PINS`] and the two [`WEAK_ENTRIES`])
/// end normally, and every cleanup job they make with them, in a probe agent that runs the
/// corpus under `setup`: the entries need slots in the arena of objects and bytes of the budget,
/// which the budget of [`keeping_loop_budget`] leaves above the loop that keeps its objects
/// only as far as the pins, once dropped, and the slots the earlier scripts left give, and that
/// moves with every object a realm gains. The probe may run the entries, since the test finds
/// a difference between two runs, not a leak of them.
fn entries_fit(setup: CorpusSetup) -> bool {
    let (mut agent, realm) = corpus_agent(setup);
    for index in 0..CORPUS.len() {
        run_item(&mut agent, &realm, index);
    }
    let lines = &agent.host().state::<Transcript>().lines;
    let ends_normally = |index: usize| {
        let wanted = format!("{index}: normal ");
        lines.iter().any(|line| line.starts_with(&wanted))
    };
    (CORPUS.len() - 3..CORPUS.len()).all(ends_normally)
        && lines
            .iter()
            .all(|line| !line.contains(": run_job ") || line.contains(": run_job normal;"))
}

/// The brand of the objects [`pin_objects`] makes.
const PIN_BRAND: Brand = Brand(133);

/// The global object and the keys `pin` and `next`, rooted once, so that a call of
/// [`pin_objects`] makes the objects it keeps and nothing else: no root, no string.
struct PinRoots {
    global: Root,
    pin: Root,
    next: Root,
}

impl PinRoots {
    fn new(agent: &mut Agent<Scripted>, realm: &Realm) -> PinRoots {
        let global = agent.global_object(realm).unwrap();
        let (pin, next) = agent
            .with_cx(realm, |cx| {
                let pin = cx.new_string("pin").unwrap();
                let next = cx.new_string("next").unwrap();
                (
                    cx.root(Value::String(pin)).unwrap(),
                    cx.root(Value::String(next)).unwrap(),
                )
            })
            .unwrap();
        PinRoots { global, pin, next }
    }
}

/// Keeps `count` more objects in the global `pin`, as `count` runs of the script `pin = { next:
/// pin };` would: each a host object with no prototype whose property `next` holds the one
/// before it. The host makes them in one call, with no safe point, so that no collection runs
/// while they are made (with the collector at every safe point the script took a collection
/// per instruction for each object).
fn pin_objects(agent: &mut Agent<Scripted>, realm: &Realm, roots: &PinRoots, count: u64) {
    agent
        .with_cx(realm, |cx| {
            let (Value::Object(global), Value::String(pin), Value::String(next)) = (
                cx.get(&roots.global).unwrap(),
                cx.get(&roots.pin).unwrap(),
                cx.get(&roots.next).unwrap(),
            ) else {
                panic!("the roots of the pins");
            };
            let (pin, next) = (PropertyKey::String(pin), PropertyKey::String(next));
            for _ in 0..count {
                let previous = cx.get_property(global, pin).unwrap().unwrap();
                let object = cx
                    .new_host_object(HostObjectSpec {
                        prototype: Prototype::Null,
                        brand: PIN_BRAND,
                        data: None,
                        error_kind: None,
                        overrides: None,
                    })
                    .unwrap()
                    .unwrap();
                cx.set(object, next, previous, true).unwrap().unwrap();
                cx.set(global, pin, Value::Object(object), true)
                    .unwrap()
                    .unwrap();
            }
        })
        .unwrap();
}

/// The memory budget of the corpus, read in a probe agent of `setup` with the budget of
/// [`corpus_limits`]: the scripts before the loop that keeps its objects, then that loop one
/// iteration per entry for at most half of `steps_per_entry`, the budget the reading before the
/// largest rise of `heap_bytes()` so far plus half of that rise. The loop stops at the first
/// rise that gives a budget both checks below pass: the iterations after it would run in every
/// probe and change nothing.
fn keeping_loop_budget(setup: CorpusSetup) -> u64 {
    let (mut agent, realm) = corpus_agent(setup);
    let keeping = CORPUS
        .iter()
        .position(|source| source.starts_with("var h = [];"))
        .unwrap();
    for index in 0..keeping {
        run_item(&mut agent, &realm, index);
    }
    let between = agent.heap_bytes().unwrap();
    let start = parse_corpus(&mut agent, &realm, "var h = [];");
    assert!(matches!(
        agent.evaluate_script(&start).unwrap(),
        Outcome::Normal(_)
    ));
    let push = parse_corpus(&mut agent, &realm, "h.push({ a: h.length });");
    let reach = setup.limits.steps_per_entry / 2;
    let (mut spent, mut iterations) = (0, 0);
    let mut before = agent.heap_bytes().unwrap();
    let (mut rise, mut at) = (0, before);
    while spent < reach {
        let outcome = agent.evaluate_script(&push).unwrap();
        assert!(matches!(outcome, Outcome::Normal(_)), "{outcome:?}");
        spent += agent.last_entry_steps().unwrap();
        iterations += 1;
        let after = agent.heap_bytes().unwrap();
        if after.saturating_sub(before) > rise {
            (rise, at) = (after - before, before);
        }
        before = after;
        if rise > DOUBLING_FLOOR
            && rise / 2 >= ROOM_AFTER_THE_LOOP
            && (at + rise / 2).saturating_sub(between) >= LEAST_ROOM
        {
            break;
        }
    }
    let budget = at + rise / 2;
    println!(
        "corpus setup: {} kept objects; {between} bytes before the loop; in {iterations} \
         iterations ({spent} steps) the largest rise {rise} at {at}; budget {budget}",
        setup.pins
    );
    assert!(
        rise > DOUBLING_FLOOR && rise / 2 >= ROOM_AFTER_THE_LOOP,
        "no growth of an arena of {} bytes or more in the loop's reach: the loop would not end \
         by memory with room for the next script; it needs more steps or fewer free slots",
        2 * ROOM_AFTER_THE_LOOP
    );
    assert!(
        budget - between >= LEAST_ROOM,
        "the budget {budget} leaves {} bytes above {between}, less than {LEAST_ROOM}: the loop's \
         growth comes too early; it needs a later one in its reach",
        budget - between
    );
    budget
}

/// `source` parsed in a corpus agent, which must parse.
fn parse_corpus(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> swell::Script {
    match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        _ => panic!("{source} did not parse"),
    }
}

/// An agent of the corpus run under `setup`, its realm, its host functions defined and its
/// objects kept.
fn corpus_agent(setup: CorpusSetup) -> (Agent<Scripted>, Realm) {
    let (mut agent, realm) = corpus_agent_with(setup);
    let roots = PinRoots::new(&mut agent, &realm);
    pin_objects(&mut agent, &realm, &roots, setup.pins);
    (agent, realm)
}

/// An agent under the limits of `setup`, its realm, the host functions of the corpus run
/// defined and the global `pin` declared (`null`).
fn corpus_agent_with(setup: CorpusSetup) -> (Agent<Scripted>, Realm) {
    let mut agent = Agent::new(
        Scripted::new(Transcript::default(), HOOKS),
        setup.limits,
        seeds(),
    )
    .unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let global = agent.global_object(&realm).unwrap();
    agent
        .with_cx(&realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global");
            };
            let realm_ref = cx.realm_ref(&realm).unwrap();
            for (name, steps) in [
                ("print", print as swell::HostFn<Scripted>),
                ("callBack", call_back),
            ] {
                let f = cx
                    .new_host_function(realm_ref, name, 1, steps, false, None)
                    .unwrap()
                    .unwrap();
                let key = PropertyKey::String(cx.new_string(name).unwrap());
                cx.set(global, key, Value::Object(f), true)
                    .unwrap()
                    .unwrap();
            }
            let key = PropertyKey::String(cx.new_string("pin").unwrap());
            cx.set(global, key, Value::Null, true).unwrap().unwrap();
        })
        .unwrap();
    (agent, realm)
}

/// What a root of an outcome holds, as text: an object through ToString (an error as
/// `Error.prototype.toString` writes it), which may run script code.
fn root_text(agent: &mut Agent<Scripted>, realm: &Realm, root: &Root) -> String {
    agent
        .with_cx(realm, |cx| {
            let value = cx.get(root).unwrap();
            match value {
                Value::Object(_) => match cx.to_string(value).unwrap() {
                    Ok(string) => format!("object {}", cx.to_rust_string_lossy(string).unwrap()),
                    Err(abrupt) => format!("object {}", abrupt_words(cx, abrupt)),
                },
                other => text(cx, other),
            }
        })
        .unwrap()
}

/// What a normal outcome holds; for any other, the text the transcript writes: `throw` and
/// what the thrown root holds ([`root_text`]), or `terminated` and the termination.
fn outcome_text<T>(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    outcome: Outcome<T>,
) -> Result<T, String> {
    match outcome {
        Outcome::Normal(value) => Ok(value),
        Outcome::Throw(thrown) => Err(format!("throw {}", root_text(agent, realm, &thrown))),
        Outcome::Terminated(termination) => Err(format!("terminated {termination:?}")),
    }
}

/// A collection's report, the bytes before and after it, or what it answered instead.
fn collect_text(agent: &mut Agent<Scripted>, realm: &Realm) -> String {
    let outcome = agent.collect().unwrap();
    match outcome_text(agent, realm, outcome) {
        Ok(report) => format!("{} {}", report.heap_bytes_before, report.heap_bytes_after),
        Err(shown) => shown,
    }
}

/// Run the corpus item `index` in `agent` and write what it did: the parse, the outcome, the
/// steps and heap bytes the entry left, and a collection's report. The steps are read before
/// the outcome is: reading it is an entry of its own. For the two [`WEAK_ENTRIES`] (the items
/// from [`FIRST_WEAK_ENTRY`]) a microtask checkpoint runs between the entry and the collection,
/// as a host's does after each task: it empties the kept list (ClearKeptObjects), so that the
/// collection can clear a `WeakRef` whose target nothing else holds; it is written only when it
/// does not return normally. It runs for no other item: its own safe point collects, and the
/// collection report of an item before them would no longer show what that item left. After the
/// collection the driver
/// runs every cleanup job the hook kept, in the order it was given them, and writes a line for
/// each: `run_job normal`, `run_job throw <text>` or `run_job terminated <reason>`, and the
/// steps the job spent.
fn run_item(agent: &mut Agent<Scripted>, realm: &Realm, index: usize) {
    let source = CORPUS.get(index).copied().unwrap_or("");
    let (outcome, steps, bytes) = match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => {
            let outcome = agent.evaluate_script(&script).unwrap();
            let read = (
                agent.last_entry_steps().unwrap(),
                agent.heap_bytes().unwrap(),
            );
            (Ok(outcome), read.0, read.1)
        }
        Parsed::Errors(errors) => {
            let read = (
                agent.last_entry_steps().unwrap(),
                agent.heap_bytes().unwrap(),
            );
            (Err(errors), read.0, read.1)
        }
        Parsed::Terminated(termination) => (Ok(Outcome::Terminated(termination)), 0, 0),
    };
    let line = match outcome {
        Ok(Outcome::Normal(root)) => format!("normal {}", root_text(agent, realm, &root)),
        Ok(Outcome::Throw(root)) => format!("throw {}", root_text(agent, realm, &root)),
        Ok(Outcome::Terminated(termination)) => format!("terminated {termination:?}"),
        Err(errors) => {
            let messages: Vec<String> = errors
                .iter()
                .map(|error| root_text(agent, realm, error))
                .collect();
            format!("errors {}: {}", messages.len(), messages.join(" / "))
        }
    };
    if index >= FIRST_WEAK_ENTRY {
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        if let Err(shown) = outcome_text(agent, realm, checkpoint) {
            let lines = &mut agent.host_mut().state_mut::<Transcript>().lines;
            lines.push(format!("{index}: checkpoint {shown}"));
        }
    }
    let report = collect_text(agent, realm);
    agent
        .host_mut()
        .state_mut::<Transcript>()
        .lines
        .push(format!(
            "{index}: {line}; steps {steps}; heap {bytes}; collect {report}"
        ));
    let jobs = std::mem::take(&mut agent.host_mut().state_mut::<Transcript>().jobs);
    for (number, job) in jobs {
        let outcome = agent.run_job(job).unwrap();
        let steps = agent.last_entry_steps().unwrap();
        let shown = match outcome_text(agent, realm, outcome) {
            Ok(()) => "normal".to_string(),
            Err(shown) => shown,
        };
        agent
            .host_mut()
            .state_mut::<Transcript>()
            .lines
            .push(format!(
                "{index}: job {number}: run_job {shown}; steps {steps}"
            ));
    }
}

/// The transcripts of two agents with equal limits and seeds that run the corpus in one
/// process, each call of one followed by the same call of the other.
fn two_agents_interleaved(setup: CorpusSetup) -> (String, String) {
    let (mut a, realm_a) = corpus_agent(setup);
    let (mut b, realm_b) = corpus_agent(setup);
    for index in 0..CORPUS.len() {
        run_item(&mut a, &realm_a, index);
        run_item(&mut b, &realm_b, index);
    }
    (
        a.host().state::<Transcript>().lines.join("\n"),
        b.host().state::<Transcript>().lines.join("\n"),
    )
}

/// The variable that makes this test binary a child that prints the corpus transcript.
const CHILD: &str = "SWELL_DETERMINISM_CHILD";
/// The lines around the transcript a child prints.
const BEGIN: &str = "--- determinism transcript begin ---";
const END: &str = "--- determinism transcript end ---";

/// A child process that runs only the test `test`, which runs the corpus and prints its
/// transcript, started and not waited for: the two children of the test run beside each other
/// and beside the test's own two agents, each in a process of its own, so that the test takes
/// the time of one of the three runs rather than of all of them.
fn spawn_child(test: TestPath, setup: CorpusSetup) -> std::process::Child {
    let exe = std::env::current_exe().unwrap();
    std::process::Command::new(exe)
        .args(["--exact", test.as_str(), "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env(
            SETUP,
            format!("{} {}", setup.limits.memory_bytes, setup.pins),
        )
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap()
}

/// The transcript a child process of [`spawn_child`] printed, once it ended.
fn child_transcript(child: std::process::Child) -> String {
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "the child failed: {}\n{stdout}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let start = stdout.find(BEGIN).map(|i| i + BEGIN.len() + 1);
    let end = stdout.find(END);
    match (start, end) {
        (Some(start), Some(end)) if start <= end => stdout
            .get(start..end)
            .unwrap_or_default()
            .trim_end()
            .to_string(),
        _ => panic!("the child printed no transcript:\n{stdout}"),
    }
}

/// What the two [`WEAK_ENTRIES`] left in a transcript, so that a transcript that equals
/// another is also one that holds the claims the epic asks the corpus to compare: the held value
/// of each cleanup callback (the callbacks print it), `deref()` after the collection for a
/// dropped target and a kept one, an object and a Symbol alike, `unregister` for a token that
/// was registered, for one that was not and on a registry with no cell, a live Symbol that is
/// neither cleared as a target nor cleaned up as a cell, and the cleanup jobs the driver ran,
/// each, in the order the hook was given them.
///
/// The callbacks of one job run in registration order (`host-interface.md`): the callbacks
/// between two `run_job` lines are those of one job, and the callbacks of each job are asserted
/// whole and in order. The order in which the jobs of one collection are handed to the host is
/// not stated by the design and is not asserted here: the two runs of the test compare it.
fn weak_references_are_read(lines: &[&str]) {
    let at = |wanted: &str| {
        lines
            .iter()
            .position(|line| *line == wanted)
            .unwrap_or_else(|| {
                panic!(
                    "the transcript has no line {wanted:?}:\n{}",
                    lines.join("\n")
                )
            })
    };
    let dropped = "gone,".repeat(WEAK_ENTRIES.0 + 1);
    at(&format!("print deref {dropped}object"));
    at("print unregister true false false");
    at("print unregister empty false");
    let mut callbacks: Vec<&str> = Vec::new();
    let mut jobs: Vec<Vec<&str>> = Vec::new();
    for line in lines {
        if let Some(held) = line.strip_prefix("print cleanup ") {
            callbacks.push(held);
        } else if line.contains(": run_job ") {
            jobs.push(std::mem::take(&mut callbacks));
        }
    }
    assert!(callbacks.is_empty(), "a callback ran outside a job");
    let numbers: Vec<String> = (0..WEAK_ENTRIES.0)
        .map(|number| number.to_string())
        .collect();
    let mut first: Vec<&str> = numbers.iter().map(String::as_str).collect();
    first.push("sym");
    for expected in [
        first,
        vec!["a-late"],
        // The callback writes `typeof wl.deref()` after the held value: the live Symbol is
        // answered, and its cell, in the registry of `a-late`, is not cleaned up.
        vec!["b0 symbol", "b1 symbol"],
    ] {
        assert!(
            jobs.contains(&expected),
            "no job whose callbacks run exactly {expected:?}, in this order: {jobs:?}"
        );
    }
    assert_eq!(jobs.len(), 3, "the jobs of the corpus: {jobs:?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.starts_with("print cleanup kept")
                || line.starts_with("print cleanup live")),
        "no callback for the cell of an object that lives, which was unregistered besides, or of a \
         Symbol that lives"
    );
    let hooked: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.starts_with("hook host_enqueue_finalization_registry_cleanup_job "))
        .collect();
    let ran: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.contains(": run_job "))
        .collect();
    assert!(
        hooked.len() >= 3 && hooked.len() == ran.len(),
        "the hook kept {} jobs and the driver ran {}:\n{}",
        hooked.len(),
        ran.len(),
        lines.join("\n")
    );
    for (number, (hook, run)) in hooked.iter().zip(&ran).enumerate() {
        assert!(
            hook.ends_with(&format!("FinalizationRegistryCleanup job {number}")),
            "{hook}"
        );
        assert!(
            run.contains(&format!(": job {number}: run_job normal; steps ")),
            "the job {number} runs in the order the hook was given them, and normally: {run}"
        );
    }
}

/// HOST-133: the corpus run by two agents with equal limits and seeds in one process, and by
/// child processes ([`host_133_children`]), gives the same transcript of hook calls, host
/// function calls, outcomes, `last_entry_steps()`, `heap_bytes()` and collection reports, byte
/// for byte. The corpus
/// reaches every outcome: normal, throw, a parse error, and the step and memory budgets, the
/// frame depth and the string length. The memory budget and the objects a corpus agent keeps
/// are measured once, in this process ([`corpus_setup`]), and handed to the children.
#[test]
fn host_133_same_calls_same_hooks_same_outcomes() {
    if std::env::var_os(CHILD).is_some() {
        let (mut agent, realm) = corpus_agent(corpus_setup());
        for index in 0..CORPUS.len() {
            run_item(&mut agent, &realm, index);
        }
        let a = agent.host().state::<Transcript>().lines.join("\n");
        println!("{BEGIN}\n{a}\n{END}");
        return;
    }
    let setup = corpus_setup();
    let test = test_path!("host_133_same_calls_same_hooks_same_outcomes");
    let children: Vec<_> = (0..host_133_children())
        .map(|_| spawn_child(test.clone(), setup))
        .collect();
    let (a, b) = two_agents_interleaved(setup);
    assert_eq!(a, b, "two agents in one process");
    let lines: Vec<&str> = a.lines().collect();
    for expected in [
        "normal",
        "throw",
        "errors 1",
        "terminated StepBudget",
        "terminated MemoryBudget",
        "frame_depth",
        "string_length",
        "callBack normal",
        "callBack throw",
        "print ",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(expected)),
            "the corpus reaches {expected:?}:\n{a}"
        );
    }
    weak_references_are_read(&lines);
    for (child, transcript) in children.into_iter().map(child_transcript).enumerate() {
        assert_eq!(transcript, a, "child process {child} and this one");
    }
}

/// The child processes of HOST-133, each compared with this process (and so with each other):
/// two in the default mode, one with the feature `collect-every-safe-point`, in the gate and in
/// the lane `slow` (`SWELL_FULL_COUNTS=1`) alike, still two processes against each other. The
/// corpus runs four times with two children, and with them the test took 5.3 CPU seconds in
/// that mode, run alone, the most of any test there (5.7 in the lane, against 4.3 with one,
/// measured on 2026-11-22: 1.4 a run of the corpus, every step of it marking the heap).
fn host_133_children() -> usize {
    if cfg!(feature = "collect-every-safe-point") {
        1
    } else {
        2
    }
}

/// When the host of the module corpus parses a module of a graph.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parse {
    /// Before the graph is loaded, by the agent (`parse_module`, or `parse_json_module` for a
    /// specifier that ends in `.json`): the host keeps the module and reads its status after
    /// each call.
    Before,
    /// In the load hook, on the hook's context (`HookCx::parse_module`, or
    /// `HookCx::parse_json_module` for a specifier that ends in `.json`), when a request first
    /// names it in the graph's load.
    OnRequest,
    /// In the load hook, as [`Parse::OnRequest`], except that the host finishes the first
    /// request for it with a `TypeError` it makes (`HookCx::new_error`): the graph's load
    /// rejects, and the host loads the root again ([`Phase::Reload`]).
    RefusedOnce,
}

/// One root of the module corpus: the module the host loads, links and evaluates, and the
/// modules of its graph by specifier, the root first.
struct Graph {
    root: &'static str,
    modules: &'static [(&'static str, Parse, &'static str)],
}

/// The corpus of modules of HOST-159, a constant beside the scripts' [`CORPUS`]: each graph is
/// run in this order in one agent ([`PHASES`]). It reaches each part of slice 11 a host
/// drives with no `import()`: a graph of five modules with a cycle, named and namespace
/// imports and `export * as`, each body writing its name, the root of the cycle the statuses
/// of the modules (`statuses()`, [`module_agent`]); a module with top-level `await` on a
/// promise another module of the graph resolves, which four modules wait for, imported in
/// an order other than the one they run in; four modules waiting for one with top-level
/// `await`, gathered in an order other than their [[AsyncEvaluationOrder]], which the sort of
/// AsyncModuleExecutionFulfilled restores; `import.meta` read twice, with two properties; a
/// JSON module imported by name and as a namespace; a request with the attribute
/// `type: "json"`, which this host does not support (HOST-58: the load rejects and no hook is
/// called); a graph whose link fails, with a JSON module in it; and a graph whose load the
/// host rejects once and makes again, a module parsed in the hook and a JSON module parsed in
/// the hook in it, the module its root already holds asked for no more.
const MODULE_CORPUS: &[Graph] = &[
    Graph {
        root: "./main.mjs",
        modules: &[
            (
                "./main.mjs",
                Parse::Before,
                r#"import { a, readB } from "./a.mjs";
import * as nsB from "./b.mjs";
import { c } from "./b.mjs";
print("main", a, readB(), Object.keys(nsB).join(), c.d, c.e.e, c.e.default, Object.prototype.toString.call(nsB));"#,
            ),
            (
                "./a.mjs",
                Parse::Before,
                r#"import { b, readA } from "./b.mjs";
export const a = "a";
export function readB() { return b + readA(); }
print("a");
statuses();"#,
            ),
            (
                "./b.mjs",
                Parse::Before,
                r#"import { a } from "./a.mjs";
export * as c from "./c.mjs";
export const b = "b";
export function readA() { return a; }
print("b");"#,
            ),
            (
                "./c.mjs",
                Parse::Before,
                r#"export * as e from "./e.mjs";
export const d = "d";
print("c");"#,
            ),
            (
                "./e.mjs",
                Parse::Before,
                r#"export const e = "e";
export default 5;
print("e");"#,
            ),
        ],
    },
    Graph {
        root: "./tla-root.mjs",
        modules: &[
            (
                "./tla-root.mjs",
                Parse::Before,
                r#"import { late } from "./tla.mjs";
import "./p1.mjs";
import "./p3.mjs";
import "./release.mjs";
print("tla-root", late);"#,
            ),
            (
                "./gate.mjs",
                Parse::Before,
                r#"export let release;
export const gate = new Promise(function (resolve) { release = resolve; });"#,
            ),
            (
                "./tla.mjs",
                Parse::Before,
                r#"import { gate } from "./gate.mjs";
print("tla before");
export const late = await gate;
print("tla after", late);"#,
            ),
            (
                "./p1.mjs",
                Parse::Before,
                r#"import "./tla.mjs";
import "./p2.mjs";
print("p1");"#,
            ),
            (
                "./p2.mjs",
                Parse::Before,
                r#"import "./tla.mjs";
print("p2");"#,
            ),
            (
                "./p3.mjs",
                Parse::Before,
                r#"import "./tla.mjs";
print("p3");"#,
            ),
            (
                "./release.mjs",
                Parse::Before,
                r#"import { release } from "./gate.mjs";
print("release");
release("late");"#,
            ),
        ],
    },
    Graph {
        root: "./order-root.mjs",
        modules: &[
            (
                "./order-root.mjs",
                Parse::Before,
                r#"import "./order-a.mjs";
import "./order-b.mjs";
import "./order-c.mjs";
print("order-root");"#,
            ),
            (
                "./order-tla.mjs",
                Parse::Before,
                r#"await 0;
print("order-tla");"#,
            ),
            (
                "./order-a.mjs",
                Parse::Before,
                r#"import "./order-tla.mjs";
print("order-a");"#,
            ),
            (
                "./order-b.mjs",
                Parse::Before,
                r#"import "./order-tla.mjs";
print("order-b");"#,
            ),
            (
                "./order-c.mjs",
                Parse::Before,
                r#"import "./order-a.mjs";
print("order-c");"#,
            ),
        ],
    },
    Graph {
        root: "./meta.mjs",
        modules: &[(
            "./meta.mjs",
            Parse::Before,
            r#"var first = import.meta;
var second = import.meta;
print("meta", first === second, Object.keys(first).join(), first.host, first.url, Object.getPrototypeOf(first));"#,
        )],
    },
    Graph {
        root: "./json-root.mjs",
        modules: &[
            (
                "./json-root.mjs",
                Parse::Before,
                r#"import data from "./data.json";
import * as whole from "./data.json";
print("json", data.n, data.list.join(), data.nested.k, whole.default === data, Object.keys(whole).join());"#,
            ),
            (
                "./data.json",
                Parse::Before,
                r#"{"n": 1.5, "list": [1, "two", null, true], "nested": {"k": "v"}}"#,
            ),
        ],
    },
    Graph {
        root: "./json-typed.mjs",
        modules: &[
            (
                "./json-typed.mjs",
                Parse::Before,
                r#"import data from "./typed.json" with { type: "json" };
print("never", data);"#,
            ),
            ("./typed.json", Parse::OnRequest, "[1]"),
        ],
    },
    Graph {
        root: "./broken.mjs",
        modules: &[
            (
                "./broken.mjs",
                Parse::Before,
                r#"import data from "./broken-data.json";
import { partner } from "./partner.mjs";
export const broken = 1;
print("never", data, partner);"#,
            ),
            ("./broken-data.json", Parse::Before, r#"{"never": true}"#),
            (
                "./partner.mjs",
                Parse::Before,
                r#"import { broken, missing } from "./broken.mjs";
export const partner = 2;"#,
            ),
        ],
    },
    Graph {
        root: "./retry.mjs",
        modules: &[
            (
                "./retry.mjs",
                Parse::Before,
                r#"import "./held.mjs";
import data from "./flaky.json";
print("retry", data.again);"#,
            ),
            ("./held.mjs", Parse::OnRequest, r#"print("held");"#),
            ("./flaky.json", Parse::RefusedOnce, r#"{"again": true}"#),
        ],
    },
];

/// The calls the host makes for each graph of the module corpus, in order; each is written as
/// one line, with the steps of its entry, `heap_bytes()` after it and the status of each kept
/// module. Two agents of one process make each call of a graph one after the other.
#[derive(Clone, Copy)]
enum Phase {
    /// Parse every module of the graph the host keeps ([`Parse::Before`]).
    Parse,
    /// `load_requested_modules` of the root, the state of its promise and the calls of the
    /// load hook.
    Load,
    /// For a graph with a module the host refuses once ([`Parse::RefusedOnce`]): the load
    /// again, as [`Phase::Load`] writes it; a request the root already holds calls no hook.
    Reload,
    /// `link` of the root.
    Link,
    /// `evaluate_module` of the root, and the state of its promise.
    Evaluate,
    /// A microtask checkpoint, and the state of the evaluation's promise after it.
    Checkpoint,
    /// The load's promise again, the root's evaluation error and a collection's report.
    Read,
}

/// The phases of one graph of the module corpus, in order.
const PHASES: [Phase; 7] = [
    Phase::Parse,
    Phase::Load,
    Phase::Reload,
    Phase::Link,
    Phase::Evaluate,
    Phase::Checkpoint,
    Phase::Read,
];

/// The limits of the module corpus: the test limits, which nothing of the corpus comes near
/// in either collection mode.
fn module_limits() -> Limits {
    limits()
}

/// The host function `statuses` of the module corpus: writes the status of each module the
/// host keeps, in the order of the graph, read while a body runs.
fn body_statuses(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let shown = statuses_on(cx);
    cx.host_mut()
        .state_mut::<Transcript>()
        .lines
        .push(format!("statuses of the body {shown}"));
    Ok(Value::Undefined)
}

/// The status of each module the host keeps, in the order the host got them: the modules the
/// agent parsed for the graph, then those the load hook parsed, whose handles the host keeps
/// past their entry (a read of a handle whose record is gone answers its error).
fn statuses_on(cx: &Cx<'_, Scripted>) -> String {
    let state = cx.host().state::<Transcript>();
    let kept = state.kept.iter().map(|(name, module)| {
        let status = cx.module_ref(module).and_then(|m| cx.module_status(m));
        (*name, status)
    });
    let parsed = state
        .parsed
        .iter()
        .map(|&(name, module)| (name, cx.module_status(module)));
    let shown: Vec<String> = kept
        .chain(parsed)
        .map(|(name, status)| match status {
            Ok(status) => format!("{name} {status:?}"),
            Err(error) => format!("{name} error {error:?}"),
        })
        .collect();
    shown.join(", ")
}

/// An agent of the module corpus, its realm, the host functions of the corpus run and
/// `statuses` ([`body_statuses`]) defined, and the realm the load hook parses in given to its
/// host.
fn module_agent() -> (Agent<Scripted>, Realm) {
    let (mut agent, realm) = corpus_agent_with(CorpusSetup {
        limits: module_limits(),
        pins: 0,
    });
    let global = agent.global_object(&realm).unwrap();
    let realm_ref = agent
        .with_cx(&realm, |cx| {
            let Value::Object(global) = cx.get(&global).unwrap() else {
                panic!("the global");
            };
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let function = cx
                .new_host_function(realm_ref, "statuses", 0, body_statuses, false, None)
                .unwrap()
                .unwrap();
            let key = PropertyKey::String(cx.new_string("statuses").unwrap());
            cx.set(global, key, Value::Object(function), true)
                .unwrap()
                .unwrap();
            realm_ref
        })
        .unwrap();
    agent.host_mut().state_mut::<Transcript>().realm = Some(realm_ref);
    (agent, realm)
}

/// Add `line` to the transcript of `agent`.
fn write(agent: &mut Agent<Scripted>, line: String) {
    agent.host_mut().state_mut::<Transcript>().lines.push(line);
}

/// The steps of the last entry and `heap_bytes()` after it, read before anything else enters
/// the agent.
fn entry_reads(agent: &Agent<Scripted>) -> String {
    format!(
        "steps {}; heap {}",
        agent.last_entry_steps().unwrap(),
        agent.heap_bytes().unwrap()
    )
}

/// The module the host kept for `specifier`.
fn kept(agent: &Agent<Scripted>, specifier: &str) -> Rc<Module> {
    agent
        .host()
        .state::<Transcript>()
        .kept
        .iter()
        .find(|(name, _)| *name == specifier)
        .map(|(_, module)| Rc::clone(module))
        .unwrap_or_else(|| panic!("the host keeps no module {specifier}"))
}

/// The status of each module the host keeps ([`statuses_on`]), read after a call.
fn statuses(agent: &mut Agent<Scripted>, realm: &Realm) -> String {
    match agent.with_cx(realm, |cx| statuses_on(cx)) {
        Ok(shown) => shown,
        Err(error) => format!("with_cx answered {error:?}"),
    }
}

/// The state of the promise `promise` holds, with what it settled with.
fn promise_text(agent: &mut Agent<Scripted>, realm: &Realm, promise: &Root) -> String {
    match agent.promise_state(promise).unwrap() {
        PromiseState::Pending => "pending".to_string(),
        PromiseState::Fulfilled(value) => format!("fulfilled {}", root_text(agent, realm, &value)),
        PromiseState::Rejected(value) => format!("rejected {}", root_text(agent, realm, &value)),
    }
}

/// Parse the module `specifier` of a graph by the agent and keep it; what the parse answered.
fn parse_kept(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    specifier: &'static str,
    source: &str,
) -> String {
    let (module, shown) = if specifier.ends_with(".json") {
        let outcome = agent
            .parse_json_module(realm, Source::Utf8(source))
            .unwrap();
        let reads = entry_reads(agent);
        match outcome {
            Outcome::Normal(module) => (Some(module), format!("module; {reads}")),
            Outcome::Throw(thrown) => (
                None,
                format!("throw {}; {reads}", root_text(agent, realm, &thrown)),
            ),
            Outcome::Terminated(termination) => (None, format!("terminated {termination:?}")),
        }
    } else {
        let parsed = agent
            .parse_module(realm, Source::Utf8(source), None)
            .unwrap();
        let reads = entry_reads(agent);
        match parsed {
            Parsed::Parsed(module) => (Some(module), format!("module; {reads}")),
            Parsed::Errors(errors) => (None, format!("errors {}; {reads}", errors.len())),
            Parsed::Terminated(termination) => (None, format!("terminated {termination:?}")),
        }
    };
    if let Some(module) = module {
        agent
            .host_mut()
            .state_mut::<Transcript>()
            .kept
            .push((specifier, Rc::new(module)));
    }
    shown
}

/// `load_requested_modules` of the root `root`, written as the line `word`: the state of its
/// promise, the calls of the load hook, the steps and heap bytes of the entry and the status
/// of each module the host keeps. The modules the hook parsed in an earlier load of the
/// graph stay the host's. The promise of the first load is kept for [`Phase::Read`].
fn load_phase(agent: &mut Agent<Scripted>, realm: &Realm, root: &str, word: &str) {
    let module = kept(agent, root);
    agent.host_mut().state_mut::<Transcript>().hook_calls = 0;
    let outcome = agent.load_requested_modules(&module, None).unwrap();
    let reads = entry_reads(agent);
    let calls = agent.host().state::<Transcript>().hook_calls;
    let shown = match outcome_text(agent, realm, outcome) {
        Ok(promise) => {
            let shown = promise_text(agent, realm, &promise);
            let state = agent.host_mut().state_mut::<Transcript>();
            if state.loaded.is_none() {
                state.loaded = Some(promise);
            }
            format!("promise {shown}")
        }
        Err(shown) => shown,
    };
    let statuses = statuses(agent, realm);
    write(
        agent,
        format!("{word} {root}: {shown}; hook calls {calls}; {reads}; statuses {statuses}"),
    );
}

/// Make the call `phase` of `graph` in `agent` and write it to the transcript.
fn run_module_phase(
    agent: &mut Agent<Scripted>,
    realm: &Realm,
    graph: &'static Graph,
    phase: Phase,
) {
    let root = graph.root;
    match phase {
        Phase::Parse => {
            let state = agent.host_mut().state_mut::<Transcript>();
            state.graph = Some(graph);
            state.kept.clear();
            state.parsed.clear();
            state.refused.clear();
            state.loaded = None;
            state.evaluated = None;
            for &(specifier, when, source) in graph.modules {
                if when == Parse::Before {
                    let shown = parse_kept(agent, realm, specifier, source);
                    write(agent, format!("parse {specifier}: {shown}"));
                }
            }
        }
        Phase::Load => load_phase(agent, realm, root, "load"),
        Phase::Reload => {
            let refuses = graph
                .modules
                .iter()
                .any(|&(_, when, _)| when == Parse::RefusedOnce);
            if refuses {
                load_phase(agent, realm, root, "reload");
            }
        }
        Phase::Link => {
            let module = kept(agent, root);
            let linked = agent.link(&module);
            let reads = entry_reads(agent);
            let shown = match linked {
                Ok(Outcome::Normal(())) => "normal".to_string(),
                Ok(Outcome::Throw(thrown)) => format!("throw {}", root_text(agent, realm, &thrown)),
                Ok(Outcome::Terminated(termination)) => format!("terminated {termination:?}"),
                Err(error) => format!("error {error:?}"),
            };
            let statuses = statuses(agent, realm);
            write(
                agent,
                format!("link {root}: {shown}; {reads}; statuses {statuses}"),
            );
        }
        Phase::Evaluate => {
            let module = kept(agent, root);
            let evaluated = agent.evaluate_module(&module);
            let reads = entry_reads(agent);
            let shown = match evaluated {
                Ok(outcome) => match outcome_text(agent, realm, outcome) {
                    Ok(promise) => {
                        let shown = promise_text(agent, realm, &promise);
                        agent.host_mut().state_mut::<Transcript>().evaluated = Some(promise);
                        format!("promise {shown}")
                    }
                    Err(shown) => shown,
                },
                Err(error) => format!("error {error:?}"),
            };
            let statuses = statuses(agent, realm);
            write(
                agent,
                format!("evaluate {root}: {shown}; {reads}; statuses {statuses}"),
            );
        }
        Phase::Checkpoint => {
            let outcome = agent.perform_microtask_checkpoint().unwrap();
            let reads = entry_reads(agent);
            let report = match outcome_text(agent, realm, outcome) {
                Ok(report) => format!(
                    "promise jobs {}, host microtasks {}",
                    report.promise_jobs, report.host_microtasks
                ),
                Err(shown) => shown,
            };
            let evaluated = agent.host_mut().state_mut::<Transcript>().evaluated.take();
            let shown = match &evaluated {
                Some(promise) => promise_text(agent, realm, promise),
                None => "none".to_string(),
            };
            let statuses = statuses(agent, realm);
            write(
                agent,
                format!(
                    "checkpoint {root}: {report}; {reads}; evaluation {shown}; statuses {statuses}"
                ),
            );
        }
        Phase::Read => {
            let loaded = agent.host_mut().state_mut::<Transcript>().loaded.take();
            let load = match &loaded {
                Some(promise) => promise_text(agent, realm, promise),
                None => "none".to_string(),
            };
            let module = kept(agent, root);
            let error = match agent.module_evaluation_error(&module).unwrap() {
                Some(error) => root_text(agent, realm, &error),
                None => "none".to_string(),
            };
            let report = collect_text(agent, realm);
            write(
                agent,
                format!("read {root}: load {load}; evaluation error {error}; collect {report}"),
            );
        }
    }
}

/// Run the module corpus in `agents`, each call of a graph made by every agent in turn before
/// the next call.
fn run_module_corpus(agents: &mut [(Agent<Scripted>, Realm)]) {
    for graph in MODULE_CORPUS {
        for phase in PHASES {
            for (agent, realm) in agents.iter_mut() {
                run_module_phase(agent, realm, graph, phase);
            }
        }
    }
}

/// The transcript of `agent`.
fn transcript_of(agent: &Agent<Scripted>) -> String {
    agent.host().state::<Transcript>().lines.join("\n")
}

/// Lines the transcript of the module corpus holds, each a part of slice 11 the corpus
/// reaches, as the draft and the delivered stories have the engine answer.
const MODULE_CORPUS_REACHES: &[&str] = &[
    // The cycle: `b` asks for `a`, which the host finishes with the module it kept.
    "hook host_load_imported_module \"./a.mjs\" [] from ./b.mjs",
    "finish ./a.mjs: normal; New",
    // The bodies in evaluation order, the leaf first; while `a` runs, `b` is still
    // `evaluating`: `a` is the root of the cycle, which ends with it.
    "print e",
    "print c",
    "print b",
    "print a",
    "statuses of the body ./main.mjs Evaluating, ./a.mjs Evaluating, ./b.mjs Evaluating, ./c.mjs Evaluated, ./e.mjs Evaluated",
    // Named imports, a namespace's keys in code-unit order, `export * as`, its tag.
    "print main a ba b,c,readA d e 5 [object Module]",
    // Every module the host keeps, the leaf too, with its status after `evaluate_module`.
    "statuses ./main.mjs Evaluated, ./a.mjs Evaluated, ./b.mjs Evaluated, ./c.mjs Evaluated, ./e.mjs Evaluated",
    // Top-level `await`: the graph pending after `evaluate_module`, settled in the checkpoint;
    // the four modules that wait for `tla` run in the order of [[AsyncEvaluationOrder]], not in
    // the order the root imports them.
    "print tla before",
    "print release",
    "evaluate ./tla-root.mjs: promise pending",
    "print tla after late",
    "print p2",
    "print p1",
    "print p3",
    "print tla-root late",
    "evaluation fulfilled undefined",
    // Four modules wait for `order-tla`, gathered as `a`, `c`, `b`, root (`c` waits for `a`,
    // so it is gathered right after it) and run in [[AsyncEvaluationOrder]]: the sort orders
    // them.
    "evaluate ./order-root.mjs: promise pending",
    "print order-tla",
    "print order-a",
    "print order-b",
    "print order-c",
    "print order-root",
    "evaluation fulfilled undefined",
    // `import.meta` read twice: one object, one pair of hook calls, two properties in order.
    "hook host_get_import_meta_properties ./meta.mjs",
    "hook host_finalize_import_meta ./meta.mjs",
    "print meta true host,url 159 ./meta.mjs null",
    // A JSON module by name and as a namespace, its status written with the root's.
    "print json 1.5 1,two,,true v true default",
    "statuses ./json-root.mjs Evaluated, ./data.json Evaluated",
    // A request with `type: "json"` on a host that supports no attribute (HOST-58).
    "load ./json-typed.mjs: promise rejected object SyntaxError",
    // The link that fails: a `SyntaxError`, the modules of the stack `Unlinked`, the JSON
    // module that call made `Linked` a component of its own.
    "link ./broken.mjs: throw object SyntaxError",
    "statuses ./broken.mjs Unlinked, ./broken-data.json Linked, ./partner.mjs Unlinked",
    // A load the host rejects once, with a module parsed in the hook before it.
    "hook host_load_imported_module \"./held.mjs\" [] from ./retry.mjs",
    "parse in the hook ./held.mjs",
    "finish ./held.mjs: normal; New",
    "hook host_load_imported_module \"./flaky.json\" [] from ./retry.mjs",
    "refuse ./flaky.json",
    "load ./retry.mjs: promise rejected object TypeError: the host refuses ./flaky.json once; hook calls 2",
    // The modules parsed in the hook are kept and have their status written after each
    // later call, in the order the host got them.
    "statuses ./retry.mjs New, ./held.mjs New",
    // The load again: the root holds `held.mjs`, so the one hook call is for the JSON
    // module, parsed in the hook.
    "hook host_load_imported_module \"./flaky.json\" [] from ./retry.mjs",
    "parse in the hook ./flaky.json",
    "reload ./retry.mjs: promise fulfilled undefined; hook calls 1",
    "statuses ./retry.mjs Unlinked, ./held.mjs Unlinked, ./flaky.json Unlinked",
    "link ./retry.mjs: normal",
    "statuses ./retry.mjs Linked, ./held.mjs Linked, ./flaky.json Linked",
    "print held",
    "print retry true",
    "statuses ./retry.mjs Evaluated, ./held.mjs Evaluated, ./flaky.json Evaluated",
];

/// Text the `Debug` form of an outcome, a completion or a handle writes, which holds the
/// agent's key for a root or a handle: no line of the module corpus's transcript has it. A
/// corpus line that must hold one of `Ok(`, `Err(` or `key: ` narrows the guard in the same
/// change.
const DEBUG_TEXT: &[&str] = &[
    "Normal(",
    "Throw(",
    "Terminated(",
    "Ok(",
    "Err(",
    "Root {",
    "handle:",
    "key: ",
];

/// HOST-159 (`docs/design/host-interface.md`, decision 19): the module corpus
/// ([`MODULE_CORPUS`]) run by two agents with equal limits and seeds in one process, their
/// calls interleaved, and by two child processes ([`spawn_child`], this test binary started
/// again with `SWELL_DETERMINISM_CHILD` set and this test's path), gives the same transcript
/// of hook calls with their arguments, host function calls, outcomes, `last_entry_steps()`,
/// `heap_bytes()` and collection reports, byte for byte.
#[test]
fn host_159_a_corpus_of_modules_makes_the_same_calls_in_one_process_and_across_two() {
    if std::env::var_os(CHILD).is_some() {
        let mut agents = [module_agent()];
        run_module_corpus(&mut agents);
        println!("{BEGIN}\n{}\n{END}", transcript_of(&agents[0].0));
        return;
    }
    let test = test_path!(
        "host_159_a_corpus_of_modules_makes_the_same_calls_in_one_process_and_across_two"
    );
    let setup = CorpusSetup {
        limits: module_limits(),
        pins: 0,
    };
    let children: Vec<_> = (0..2).map(|_| spawn_child(test.clone(), setup)).collect();
    let mut agents = [module_agent(), module_agent()];
    run_module_corpus(&mut agents);
    let (a, b) = (transcript_of(&agents[0].0), transcript_of(&agents[1].0));
    assert_eq!(a, b, "two agents in one process");
    let mut from = 0;
    for expected in MODULE_CORPUS_REACHES {
        let at = a[from..].find(expected).map(|at| from + at);
        let Some(at) = at else {
            panic!("the module corpus reaches {expected:?} after byte {from}:\n{a}");
        };
        from = at + expected.len();
    }
    for name in [
        "host_get_import_meta_properties",
        "host_finalize_import_meta",
    ] {
        assert_eq!(
            a.matches(&format!("hook {name} ")).count(),
            1,
            "one call of {name} for import.meta read twice:\n{a}"
        );
    }
    assert!(
        !a.contains("host_load_imported_module \"./typed.json\""),
        "a request with an attribute the host does not support calls no hook (HOST-58):\n{a}"
    );
    for debug in DEBUG_TEXT {
        assert!(
            !a.contains(debug),
            "no line is the Debug text of an outcome or a handle ({debug:?}):\n{a}"
        );
    }
    for (child, transcript) in children.into_iter().map(child_transcript).enumerate() {
        assert_eq!(transcript, a, "child process {child} and this one");
    }
}

/// The keys of the key-order tests. HOST-25 and HOST-214 state 10,000 keys: the lane `slow`
/// (`SWELL_FULL_COUNTS=1`) runs 10,000 in the default mode, and 100 with the feature
/// `collect-every-safe-point`, where every builtin call collects a heap that holds them all
/// (the largest count measured under 20 s of wall time on the build node: HOST-25 took 16.2 s
/// at 100 keys in a run of the whole lane, 21.8 s at 200 run alone); the gate runs 1,000 and
/// 12. Each of the four counts is past
/// the size above which a property list and an entry table keep an index map keyed by
/// `hash_key` (8 entries), so an order that follows the index map, and so `hash_key`, differs
/// between the two agents of HOST-25 at each of them: an iteration planted to follow the index
/// map made HOST-25 red at 1,000 and at 12 keys. HOST-214 compares two processes with the same
/// `Seeds`, so it catches an order that depends on the process, at any count past the index
/// map. What only the full count adds is a table through more growths of its storage.
fn ordered_keys() -> u32 {
    let full = std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1");
    match (cfg!(feature = "collect-every-safe-point"), full) {
        (false, true) => 10_000,
        (false, false) => 1_000,
        (true, true) => 100,
        (true, false) => 12,
    }
}

/// A script that inserts `count` keys into an object, a `Map` and a `Set` (each third key a
/// String, a Number or an object), deletes every third and answers the three in iteration
/// order as one String: the object's own keys by `for`-`in`, then the Map's keys with their
/// values by `forEach`, then the Set's values by `for`-`of`, an object key by its number.
fn key_order_script(count: u32) -> String {
    format!(
        "var o = {{}}, m = new Map(), s = new Set(), keys = [], out = [];\n\
         for (var i = 0; i < {count}; i++) {{\n\
           var key = i % 3 === 0 ? \"k\" + i : i % 3 === 1 ? i * 1.5 : {{ n: i }};\n\
           keys.push(key); o[\"p\" + i] = i; m.set(key, i); s.add(key);\n\
         }}\n\
         for (var i = 0; i < {count}; i += 3) {{ delete o[\"p\" + i]; m.delete(keys[i]); s.delete(keys[i]); }}\n\
         function shown(key) {{ return typeof key === \"object\" ? \"o\" + key.n : String(key); }}\n\
         for (var p in o) out.push(p);\n\
         m.forEach(function (v, k) {{ out.push(shown(k) + \"=\" + v); }});\n\
         for (var v of s) out.push(shown(v));\n\
         out.length + \":\" + out.join();"
    )
}

/// The limits of the key-order tests: the test limits with a step budget no run reaches.
fn key_order_limits() -> Limits {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 40;
    limits
}

/// The text the script of [`key_order_script`] answers in a fresh agent of `seeds`.
fn key_order(seeds: swell::Seeds) -> String {
    let mut agent = Agent::new(
        Scripted::new(Transcript::default(), HOOKS),
        key_order_limits(),
        seeds,
    )
    .unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        Outcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let script = parse_corpus(&mut agent, &realm, &key_order_script(ordered_keys()));
    let Outcome::Normal(root) = agent.evaluate_script(&script).unwrap() else {
        panic!("the key-order script did not answer normally");
    };
    agent
        .with_cx(&realm, |cx| match cx.get(&root).unwrap() {
            Value::String(string) => cx.to_rust_string_lossy(string).unwrap(),
            other => panic!("the key-order script answered {other:?}"),
        })
        .unwrap()
}

/// HOST-25 (`docs/design/host-interface.md`, decision 3): the key order of an object, a `Map`
/// and a `Set` does not depend on `hash_key`. Two agents with equal limits and seeds but
/// `hash_key` run one script that inserts 10,000 keys into each ([`ordered_keys`]: 1,000 in the
/// gate), deletes every third and writes them in iteration order: the two transcripts are equal
/// byte for byte, and each lists the two thirds of the keys left in each of the three.
#[test]
fn host_25_key_order_does_not_depend_on_hash_key() {
    let first = key_order(seeds());
    let mut other = seeds();
    other.hash_key = [0x5a; 16];
    assert_ne!(other.hash_key, seeds().hash_key);
    let second = key_order(other);
    let left = ordered_keys() - ordered_keys().div_ceil(3);
    assert!(
        first.starts_with(&format!("{}:", 3 * left)),
        "{}",
        &first[..first.len().min(200)]
    );
    assert!(first == second, "the two transcripts differ");
}

/// HOST-214 (`docs/design/host-interface.md`, decision 3): two child processes ([`spawn_child`])
/// whose agents have the same `Seeds` print the key order of a `Map` of 10,000 keys
/// ([`ordered_keys`]: 1,000 in the gate; with an object and a `Set` beside it), and the two
/// prints are equal.
#[test]
fn host_214_two_processes_print_the_same_map_order() {
    if std::env::var_os(CHILD).is_some() {
        let order = key_order(seeds());
        println!("{BEGIN}\n{order}\n{END}");
        return;
    }
    let test = test_path!("host_214_two_processes_print_the_same_map_order");
    let setup = CorpusSetup {
        limits: key_order_limits(),
        pins: 0,
    };
    let children: Vec<_> = (0..2).map(|_| spawn_child(test.clone(), setup)).collect();
    let prints: Vec<String> = children.into_iter().map(child_transcript).collect();
    let left = ordered_keys() - ordered_keys().div_ceil(3);
    assert!(
        prints[0].starts_with(&format!("{}:", 3 * left)),
        "{}",
        &prints[0][..prints[0].len().min(200)]
    );
    assert!(prints[0] == prints[1], "the two prints differ");
}

/// Whether [`child_transcript`] of `child` panicked (failed the parent).
fn child_fails_the_parent(child: std::process::Child) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| child_transcript(child))).is_err()
}

/// The setup HOST-159 hands its children.
fn module_setup() -> CorpusSetup {
    CorpusSetup {
        limits: module_limits(),
        pins: 0,
    }
}

/// A child of HOST-159 killed before it printed fails the parent.
#[test]
fn a_killed_child_fails_the_parent() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let test = test_path!(
        "host_159_a_corpus_of_modules_makes_the_same_calls_in_one_process_and_across_two"
    );
    let mut child = spawn_child(test, module_setup());
    child.kill().unwrap();
    assert!(child_fails_the_parent(child));
}

/// A child whose path names no test runs nothing, exits 0 and prints no
/// transcript; the parent fails.
#[test]
fn a_child_that_runs_no_test_fails_the_parent() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let child = spawn_child(test_path!("no_such_test"), module_setup());
    assert!(child_fails_the_parent(child));
}

/// A child that prints the first marker and part of a transcript and then
/// panics (exit status not 0) fails the parent.
#[test]
fn a_child_that_panics_after_a_partial_transcript_fails_the_parent() {
    if std::env::var_os(CHILD).is_some() {
        println!("{BEGIN}\npartial");
        panic!("the child fails after a partial transcript");
    }
    let test = test_path!("a_child_that_panics_after_a_partial_transcript_fails_the_parent");
    let child = spawn_child(test, module_setup());
    assert!(child_fails_the_parent(child));
}

/// A child that prints the first marker and part of a transcript and exits
/// 0 fails the parent.
#[test]
fn a_child_that_prints_a_partial_transcript_fails_the_parent() {
    if std::env::var_os(CHILD).is_some() {
        println!("{BEGIN}\npartial");
        return;
    }
    let test = test_path!("a_child_that_prints_a_partial_transcript_fails_the_parent");
    let child = spawn_child(test, module_setup());
    assert!(child_fails_the_parent(child));
}

//! The hook trait (`docs/design/host-interface.md`, decisions 16 and 17; ECMA-262 Annex D,
//! `#sec-host-hooks-summary`). The agent owns the host value; a hook is an associated function
//! that receives a context, not `&mut self` (decision 1). A hook the draft gives a default has
//! that default as a provided method; job scheduling, module loading and the clock have none and
//! are required (decision 16's table). Written by `story:object-model-and-realms`.
//!
//! `Job` and `LoadRequest` are the handle types of decisions 11 and 9. `load_requested_modules`
//! makes a `LoadRequest` (`story:module-records-loading-and-module-runs`, `module/loading.rs`),
//! with its agent key and its roots (HOST-67, HOST-153); a `Job`'s come with HOST-154.

use core::cell::Cell;
use core::fmt;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use super::host_bytes::HostBytes;
use super::host_object::HostData;
use super::outcome::Completion;
use super::{Cx, HookCx};
use crate::module::loading::LoadPayload;
use crate::value::{
    ModuleRef, ObjectRef, PropertyKey, RealmRef, Root, ScriptRef, StringRef, Value,
};

/// The `[[HostDefined]]` value of a realm, script, module or job callback (decision 7).
pub type HostDefined = Rc<dyn HostData>;

/// What a generic, timeout or cleanup job is (decision 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JobKind {
    Generic,
    Timeout,
    FinalizationRegistryCleanup,
}

/// What a [`Job`] does when the host runs it (`Agent::run_job`): one variant for each kind. The
/// enum is private to the engine, so a variant added for another kind changes no public item.
pub(crate) enum JobWork {
    /// CleanupFinalizationRegistry (`#sec-cleanup-finalization-registry`) of the registry the
    /// root holds, which the job keeps alive until it is run or dropped; the guard says to the
    /// registry that the host holds a job of it.
    Cleanup(Root, OutstandingJob),
    /// The resolution of an `Atomics.waitAsync` promise (`#sec-hostenqueuegenericjob`): the
    /// promise, which the job's root keeps alive until it is run or dropped, is fulfilled with
    /// the String of `result`.
    Generic { promise: Root, result: WaitResult },
    /// The timeout of an `Atomics.waitAsync` waiter (`#sec-hostenqueuetimeoutjob`): the host runs
    /// it once the milliseconds it was given have passed; the promise is the waiter's.
    Timeout { promise: Root },
}

/// What a generic job resolves its promise with: the String `"ok"` or `"timed-out"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "made by Atomics.waitAsync, a later story")
)]
pub(crate) enum WaitResult {
    Ok,
    TimedOut,
}

impl WaitResult {
    /// The String the promise is fulfilled with.
    pub(crate) fn text(self) -> &'static str {
        match self {
            WaitResult::Ok => "ok",
            WaitResult::TimedOut => "timed-out",
        }
    }
}

/// The mark a cleanup job leaves on its registry while it exists: the registry gets no second
/// job while the host holds one that is neither run nor dropped, and gets one at a later
/// collection once this one is gone, whatever it left (`story:finalization-registry-and-cleanup-jobs`).
/// The registry holds the flag, the job holds a second owner of it, and the drop of the job,
/// which no agent code sees, clears it: no allocation, no agent.
pub(crate) struct OutstandingJob(Rc<Cell<bool>>);

impl OutstandingJob {
    /// Set `flag` and answer the guard that clears it when dropped.
    pub(crate) fn set(flag: &Rc<Cell<bool>>) -> OutstandingJob {
        flag.set(true);
        OutstandingJob(Rc::clone(flag))
    }
}

impl Drop for OutstandingJob {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// The bytes of the shared flag of [`OutstandingJob`], the counts of its `Rc` and the cell.
pub(crate) const OUTSTANDING_BYTES: u64 = 32;

/// A Job Abstract Closure handed to the host (decision 11, `#sec-jobs`). Neither `Clone` nor
/// `Copy`. It holds the key of its agent, the realm it runs in and its work. The bytes of the job
/// are the registry's: the registry reserved them with its own box before it existed, and it
/// lives as long as the job does, since the job's root holds it; a dropped job drops its root,
/// which the agent's next safe point releases, and credits no byte. A registry has one job at a
/// time: while the host holds one, no collection hands the host another of that registry. A job
/// dropped unrun, or run to a throw or a termination, leaves the cells it did not take in the
/// registry, and the next collection that finds the registry reachable offers a new job.
pub struct Job {
    key: u32,
    realm: Option<RealmRef>,
    work: JobWork,
}

impl Job {
    /// The cleanup job of the registry `registry`, whose realm is `realm`, made by the agent
    /// `key`; `outstanding` is the guard the registry's flag gave.
    pub(crate) fn cleanup(
        key: u32,
        realm: RealmRef,
        registry: Root,
        outstanding: OutstandingJob,
    ) -> Job {
        Job {
            key,
            realm: Some(realm),
            work: JobWork::Cleanup(registry, outstanding),
        }
    }

    /// The generic job of the promise `promise`, which `result` fulfils, made by the agent `key`
    /// for `realm`. The root keeps the promise alive until the job is run or dropped.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "made by Agent::enqueue_generic_job, which Atomics calls"
        )
    )]
    pub(crate) fn generic(
        key: u32,
        realm: Option<RealmRef>,
        promise: Root,
        result: WaitResult,
    ) -> Job {
        Job {
            key,
            realm,
            work: JobWork::Generic { promise, result },
        }
    }

    /// The timeout job of the waiter whose promise is `promise`, made by the agent `key` for
    /// `realm`.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "made by Agent::enqueue_timeout_job, which Atomics calls"
        )
    )]
    pub(crate) fn timeout(key: u32, realm: Option<RealmRef>, promise: Root) -> Job {
        Job {
            key,
            realm,
            work: JobWork::Timeout { promise },
        }
    }

    /// The key of the agent that made the job.
    pub(crate) fn key(&self) -> u32 {
        self.key
    }

    /// The work of the job, which the agent that runs it takes apart.
    pub(crate) fn into_work(self) -> JobWork {
        self.work
    }

    /// What the job is, from its work.
    pub fn kind(&self) -> JobKind {
        match self.work {
            JobWork::Cleanup(..) => JobKind::FinalizationRegistryCleanup,
            JobWork::Generic { .. } => JobKind::Generic,
            JobWork::Timeout { .. } => JobKind::Timeout,
        }
    }

    /// The job's realm, `None` when it has none.
    pub fn realm(&self) -> Option<RealmRef> {
        self.realm
    }
}

impl fmt::Debug for Job {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("kind", &self.kind())
            .field("realm", &self.realm)
            .finish()
    }
}

/// The referrer of a module load (`#sec-HostLoadImportedModule`): a script, a module, or a realm
/// for an `import()` with no active script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Referrer {
    Script(ScriptRef),
    Module(ModuleRef),
    Realm(RealmRef),
}

/// One import attribute of a module request (`#sec-modulerequest-record`), as written.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportAttribute {
    pub key: Vec<u16>,
    pub value: Vec<u16>,
}

/// One call of HostLoadImportedModule (decision 9; `#sec-HostLoadImportedModule`). Neither
/// `Clone` nor `Copy`: it is finished once, by moving it into `finish_loading_imported_module`
/// (HOST-62). It holds its agent's key, a root of its referrer and its payload (the
/// GraphLoadingState Record of `load_requested_modules`, whose roots keep the graph's promise
/// and its first module), the request's index in the referrer's [[RequestedModules]], and the
/// charge of its own lists; dropped unfinished, it releases its roots at the agent's next safe
/// point and its graph's promise never settles (HOST-67).
pub struct LoadRequest {
    pub(crate) key: u32,
    referrer: Referrer,
    /// The root of the referrer, which keeps it alive while the host holds the request.
    _referrer_root: Root,
    /// The index of the request in the referrer's [[RequestedModules]].
    pub(crate) index: u32,
    specifier: Vec<u16>,
    attributes: Vec<ImportAttribute>,
    host_defined: Option<HostDefined>,
    pub(crate) payload: LoadPayload,
    /// The bytes of the request's own lists, credited when it drops.
    _charge: HostBytes,
}

/// The parts of a new [`LoadRequest`], which `module/loading.rs` makes.
pub(crate) struct LoadParts {
    pub(crate) key: u32,
    pub(crate) referrer: Referrer,
    pub(crate) referrer_root: Root,
    pub(crate) index: u32,
    pub(crate) specifier: Vec<u16>,
    pub(crate) attributes: Vec<ImportAttribute>,
    pub(crate) host_defined: Option<HostDefined>,
    pub(crate) payload: LoadPayload,
    pub(crate) charge: HostBytes,
}

impl LoadRequest {
    /// The request of `parts`.
    pub(crate) fn new(parts: LoadParts) -> LoadRequest {
        LoadRequest {
            key: parts.key,
            referrer: parts.referrer,
            _referrer_root: parts.referrer_root,
            index: parts.index,
            specifier: parts.specifier,
            attributes: parts.attributes,
            host_defined: parts.host_defined,
            payload: parts.payload,
            _charge: parts.charge,
        }
    }

    /// The script, module or realm that asked for the module.
    pub fn referrer(&self) -> Referrer {
        self.referrer
    }

    /// The module specifier, as written.
    pub fn specifier(&self) -> &[u16] {
        &self.specifier
    }

    /// The import attributes, as written.
    pub fn attributes(&self) -> &[ImportAttribute] {
        &self.attributes
    }

    /// The hostDefined of LoadRequestedModules; `None` for `import()`.
    pub fn host_defined(&self) -> Option<&HostDefined> {
        self.host_defined.as_ref()
    }

    /// Whether the payload is a PromiseCapability Record (`import()`).
    pub fn is_dynamic(&self) -> bool {
        matches!(self.payload, LoadPayload::Dynamic(_))
    }
}

impl core::fmt::Debug for LoadRequest {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LoadRequest")
            .field("referrer", &self.referrer)
            .field("specifier", &self.specifier)
            .field("attributes", &self.attributes)
            .field("dynamic", &self.is_dynamic())
            .finish_non_exhaustive()
    }
}

/// Why `finish_loading_imported_module` handed its request back (decisions 6 and 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FinishErrorKind {
    /// The agent is faulted.
    Faulted,
    /// The module or the thrown value names a record that was freed, or a released root.
    StaleHandle,
    /// The request, the module or the thrown value is of another agent (HOST-153).
    ForeignHandle,
    /// The referrer has another module loaded for the request (HOST-63).
    ModuleMismatch,
    /// The request has the attribute `type: "json"` and the module is not a JSON module
    /// (HOST-64, `story:json-modules`).
    NotJsonModule,
}

/// A finish the host should not have made, with its request handed back unfinished: nothing
/// changed, and the host may finish the request again.
#[derive(Debug)]
pub struct FinishError {
    pub error: FinishErrorKind,
    pub request: LoadRequest,
}

/// The operation of HostPromiseRejectionTracker (`#sec-host-promise-rejection-tracker`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RejectionOperation {
    Reject,
    Handle,
}

/// The answer of HostResizeArrayBuffer and HostGrowSharedArrayBuffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handled {
    Handled,
    Unhandled,
}

/// The compilationType of HostEnsureCanCompileStrings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompilationType {
    DirectEval,
    IndirectEval,
    Function,
}

/// The arguments of HostEnsureCanCompileStrings (`#sec-hostensurecancompilestrings`).
#[derive(Clone, Copy, Debug)]
pub struct CompileStrings<'r> {
    pub callee_realm: RealmRef,
    pub param_strings: &'r [StringRef],
    pub body_string: StringRef,
    pub code_string: StringRef,
    pub compilation_type: CompilationType,
    pub param_args: &'r [Value],
    pub body_arg: Value,
}

/// An ISO date-time record (decision 17; `#sec-temporal-iso-date-time-records`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IsoDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub millisecond: u16,
    pub microsecond: u16,
    pub nanosecond: u16,
}

/// A Time Zone Identifier Record (`#sec-time-zone-identifier-record`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimeZoneIdentifier {
    pub identifier: String,
    pub primary: String,
}

/// The host of an agent: the value that answers the hooks (decision 16's table).
pub trait Host: Sized + 'static {
    /// HostGetSupportedImportAttributes (`#sec-hostgetsupportedimportattributes`): "it must
    /// return the same List with the same contents in the same order", so a constant.
    const SUPPORTED_IMPORT_ATTRIBUTES: &'static [&'static str] = &[];

    /// HostEnsureCanCompileStrings (`#sec-hostensurecancompilestrings`): the default "Return
    /// NormalCompletion(unused)".
    fn host_ensure_can_compile_strings(
        _cx: &mut Cx<'_, Self>,
        _request: &CompileStrings<'_>,
    ) -> Completion<()> {
        Ok(())
    }

    /// HostGetCodeForEval (`#sec-hostgetcodeforeval`): the default "Return no-code".
    fn host_get_code_for_eval(_cx: &mut HookCx<'_, Self>, _arg: ObjectRef) -> Option<StringRef> {
        None
    }

    /// HostEnsureCanAddPrivateElement (`#sec-hostensurecanaddprivateelement`): the default
    /// "Return NormalCompletion(unused)". The engine calls it only for a host object with an
    /// override table (`HostObjectSpec::overrides`), before a private field (HOST-119), a private
    /// method or a private accessor (HOST-223) is added to it, once per element (a getter and a
    /// setter of one name are one element); for any other object it calls nothing. A `Throw` is
    /// the add's throw, and the element is not added; a `Throw` value that holds a stale handle
    /// or a handle of another agent ends the run in `Terminated(EngineFault)` (decision 6). A set
    /// interrupt flag ends the run before the element is added. The `HookCx` runs no code and
    /// is no safe point.
    ///
    /// The host's duty (`#sec-hostensurecanaddprivateelement`): "Any two calls of this abstract
    /// operation with the same argument must return the same kind of Completion Record", so one
    /// object is either always refused or never. The engine does not check it. A host that
    /// breaks it gets what the adds made before the refusal: the elements of the class are
    /// added in source order, each half of an accessor where it stands (the first half calls
    /// the hook, the second joins it), up to the refused one, which throws; nothing is taken
    /// back, the run does not fault, and an accessor whose second half stands after the refused
    /// element keeps only its first half.
    fn host_ensure_can_add_private_element(
        _cx: &mut HookCx<'_, Self>,
        _obj: ObjectRef,
    ) -> Completion<()> {
        Ok(())
    }

    /// HostHasSourceTextAvailable (`#sec-hosthassourcetextavailable`): the default "Return
    /// true".
    fn host_has_source_text_available(_cx: &mut HookCx<'_, Self>, _func: ObjectRef) -> bool {
        true
    }

    /// HostMakeJobCallback (`#sec-hostmakejobcallback`): the default's [[HostDefined]] is
    /// empty.
    fn host_make_job_callback(
        _cx: &mut HookCx<'_, Self>,
        _callback: ObjectRef,
    ) -> Option<HostDefined> {
        None
    }

    /// HostCallJobCallback (`#sec-hostcalljobcallback`): the default "Return ?
    /// Call(jobCallback.[[Callback]], V, argumentsList)". The engine gave these handles, so an
    /// `Err` from the call is a broken engine invariant and ends the run in
    /// `Terminated(EngineFault)` (decision 16's table).
    fn host_call_job_callback(
        cx: &mut Cx<'_, Self>,
        callback: ObjectRef,
        _host_defined: Option<&HostDefined>,
        this: Value,
        args: &[Value],
    ) -> Completion<Value> {
        match cx.call(Value::Object(callback), this, args) {
            Ok(completion) => completion,
            Err(_) => Err(cx.agent.fault()),
        }
    }

    /// HostEnqueuePromiseJob (`#sec-hostenqueuepromisejob`): the job stays in the agent's
    /// queue (decision 11); the default does nothing more.
    fn host_enqueue_promise_job(_cx: &mut HookCx<'_, Self>, _realm: Option<RealmRef>) {}

    /// HTML's steps before a promise job (`html:hostenqueuepromisejob`): nothing by default.
    fn host_prepare_to_run_job(_cx: &mut HookCx<'_, Self>, _realm: RealmRef) {}

    /// HTML's steps after a promise job (`html:hostenqueuepromisejob`): nothing by default.
    fn host_clean_up_after_job(
        _cx: &mut HookCx<'_, Self>,
        _realm: Option<RealmRef>,
        _result: Result<(), Value>,
    ) {
    }

    /// HostEnqueueGenericJob (`#sec-hostenqueuegenericjob`). Required: a dropped job is never
    /// performed.
    fn host_enqueue_generic_job(cx: &mut HookCx<'_, Self>, job: Job);

    /// HostEnqueueTimeoutJob (`#sec-hostenqueuetimeoutjob`). Required.
    fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Self>, job: Job, milliseconds: f64);

    /// HostEnqueueFinalizationRegistryCleanupJob (`#sec-host-cleanup-finalization-registry`).
    /// Required. A collection calls it after its sweep for each registry that has a cell with an
    /// empty target and of which the host holds no job (neither run nor dropped), in slot order;
    /// `Agent::run_job` of the job calls neither `host_prepare_to_run_job` nor
    /// `host_clean_up_after_job`.
    ///
    /// For one registry the hook is called at most once in a collection, and exactly once when
    /// the host holds no job of it: while the host holds a job (kept, or running), a target that
    /// dies calls nothing, and the job it holds sees every cell emptied by then. A job the host
    /// dropped, or one that ended in a throw or a termination, leaves its cells in the registry:
    /// the next collection that finds the registry reachable and no job of it held calls the hook
    /// once for them, whether or not that collection freed a target. A job cut by a budget, and a
    /// callback that cannot be called (a revoked Proxy), lose the one cell removed before the
    /// call, never more than one for a job, and no cell is called twice.
    fn host_enqueue_finalization_registry_cleanup_job(cx: &mut HookCx<'_, Self>, job: Job);

    /// HostPromiseRejectionTracker (`#sec-host-promise-rejection-tracker`): the default does
    /// nothing.
    fn host_promise_rejection_tracker(
        _cx: &mut HookCx<'_, Self>,
        _promise: ObjectRef,
        _operation: RejectionOperation,
    ) {
    }

    /// HostLoadImportedModule (`#sec-HostLoadImportedModule`). Required: an unfinished load
    /// never finishes.
    fn host_load_imported_module(cx: &mut HookCx<'_, Self>, request: LoadRequest);

    /// HostGetImportMetaProperties (`#sec-hostgetimportmetaproperties`): the default "Return a
    /// new empty List".
    fn host_get_import_meta_properties(
        _cx: &mut HookCx<'_, Self>,
        _module: ModuleRef,
    ) -> Completion<Vec<(PropertyKey, Value)>> {
        Ok(Vec::new())
    }

    /// HostFinalizeImportMeta (`#sec-hostfinalizeimportmeta`): the default "Return unused".
    fn host_finalize_import_meta(
        _cx: &mut HookCx<'_, Self>,
        _import_meta: ObjectRef,
        _module: ModuleRef,
    ) {
    }

    /// HostResizeArrayBuffer (`#sec-hostresizearraybuffer`): the default "Return
    /// NormalCompletion(unhandled)". `ArrayBuffer.prototype.resize` calls it with the new length
    /// after its checks. The engine owns every data block, so `Handled` means the host has
    /// refused or taken over the resize: the engine's buffer stays as it was and `byteLength`
    /// reads the length it had before. `Unhandled` leaves the resize to the engine. A `Throw` is
    /// the throw of `resize`.
    fn host_resize_array_buffer(
        _cx: &mut HookCx<'_, Self>,
        _buffer: ObjectRef,
        _new_byte_length: u64,
    ) -> Completion<Handled> {
        Ok(Handled::Unhandled)
    }

    /// HostGrowSharedArrayBuffer (`#sec-hostgrowsharedarraybuffer`): the default "Return
    /// NormalCompletion(unhandled)".
    fn host_grow_shared_array_buffer(
        _cx: &mut HookCx<'_, Self>,
        _buffer: ObjectRef,
        _new_byte_length: u64,
    ) -> Completion<Handled> {
        Ok(Handled::Unhandled)
    }

    /// HTML's HostSystemUTCEpochNanoseconds (`html:hostsystemutcepochnanoseconds`), given the
    /// current realm's global object. Required: an engine with no ambient authority has no time
    /// to give.
    fn host_system_utc_epoch_nanoseconds(cx: &mut HookCx<'_, Self>, global: ObjectRef) -> i128;

    /// SystemTimeZoneIdentifier (`#sec-systemtimezoneidentifier`): "If the implementation only
    /// supports the UTC time zone, return "UTC"".
    fn system_time_zone_identifier(_cx: &mut HookCx<'_, Self>) -> String {
        "UTC".to_string()
    }

    /// GetNamedTimeZoneOffsetNanoseconds (`#sec-getnamedtimezoneoffsetnanoseconds`): the
    /// default "Return 0".
    fn get_named_time_zone_offset_nanoseconds(
        _cx: &mut HookCx<'_, Self>,
        _id: &str,
        _epoch_ns: i128,
    ) -> i128 {
        0
    }

    /// GetNamedTimeZoneEpochNanoseconds (`#sec-getnamedtimezoneepochnanoseconds`): the default
    /// « GetUTCEpochNanoseconds(isoDateTime) », empty where `swell-num` finds the clause's
    /// assertion would fail.
    fn get_named_time_zone_epoch_nanoseconds(
        _cx: &mut HookCx<'_, Self>,
        _id: &str,
        local: IsoDateTime,
    ) -> Vec<i128> {
        let date = swell_num::date::IsoDateTime {
            year: i64::from(local.year),
            month: local.month,
            day: local.day,
            hour: local.hour,
            minute: local.minute,
            second: local.second,
            millisecond: local.millisecond,
            microsecond: local.microsecond,
            nanosecond: local.nanosecond,
        };
        swell_num::date::get_utc_epoch_nanoseconds(&date)
            .into_iter()
            .collect()
    }

    /// AvailableNamedTimeZoneIdentifiers (`#sec-availablenamedtimezoneidentifiers`): "Return
    /// « the Time Zone Identifier Record { [[Identifier]]: "UTC", [[PrimaryIdentifier]]: "UTC" }
    /// »".
    fn available_named_time_zone_identifiers(
        _cx: &mut HookCx<'_, Self>,
    ) -> Vec<TimeZoneIdentifier> {
        vec![TimeZoneIdentifier {
            identifier: "UTC".to_string(),
            primary: "UTC".to_string(),
        }]
    }
}

/// The host and agents of the library's own tests.
#[cfg(test)]
pub(crate) mod test_host {
    use super::{Host, Job, LoadRequest};
    use crate::host::HookCx;
    use crate::host::agent::Agent;
    use crate::host::limits::{Limits, Seeds};
    use crate::host::outcome::Outcome;
    use crate::value::{ObjectRef, Realm};

    /// A host whose required hooks do nothing.
    pub(crate) struct NoHooks;

    impl Host for NoHooks {
        fn host_enqueue_generic_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}
        fn host_enqueue_timeout_job(_cx: &mut HookCx<'_, Self>, _job: Job, _milliseconds: f64) {}
        fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}
        fn host_load_imported_module(_cx: &mut HookCx<'_, Self>, _request: LoadRequest) {}
        fn host_system_utc_epoch_nanoseconds(
            _cx: &mut HookCx<'_, Self>,
            _global: ObjectRef,
        ) -> i128 {
            0
        }
    }

    /// The limits of the library's tests.
    pub(crate) fn limits() -> Limits {
        Limits {
            steps_per_entry: 1_000_000,
            memory_bytes: 1 << 24,
            frame_depth: 100,
            reentry_depth: 10,
            parser_nesting: 100,
            string_length: 1 << 20,
            bigint_bits: 1 << 10,
        }
    }

    /// An agent with `limits`.
    pub(crate) fn agent_with(limits: Limits) -> Agent<NoHooks> {
        match Agent::new(
            NoHooks,
            limits,
            Seeds {
                hash_key: [1; 16],
                random_seed: [2; 32],
            },
        ) {
            Ok(agent) => agent,
            Err(error) => panic!("Agent::new answered {error:?}"),
        }
    }

    /// An agent with `limits` and a realm made with no setup closure.
    pub(crate) fn agent_with_realm_and(limits: Limits) -> (Agent<NoHooks>, Realm) {
        let mut agent = agent_with(limits);
        let realm = new_realm(&mut agent);
        (agent, realm)
    }

    /// Make `realm` the realm of the entry, as `with_cx` of it does, for a unit test that runs
    /// engine operations on the agent directly (decision 7: every operation runs in an entry
    /// that names its realm).
    pub(crate) fn enter(agent: &mut Agent<NoHooks>, realm: &Realm) {
        match agent.heap.roots.get_realm(&realm.0) {
            Ok(handle) => agent.entry_realm = Some(handle),
            Err(error) => panic!("the realm answered {error:?}"),
        }
    }

    /// A realm of `agent` made with no setup closure: what `with_cx`, `Agent::call` and
    /// `Agent::construct` name as the current realm (decision 7).
    pub(crate) fn new_realm(agent: &mut Agent<NoHooks>) -> Realm {
        match agent.create_realm(None, None) {
            Ok(Outcome::Normal(realm)) => realm,
            other => panic!("create_realm answered {other:?}"),
        }
    }

    /// An agent with [`limits`] and a realm made with no setup closure.
    pub(crate) fn agent_with_realm() -> (Agent<NoHooks>, Realm) {
        agent_with_realm_and(limits())
    }

    /// What `run` takes of the budgets of `agent`, read the way the integration tests read a
    /// realm's room (`tests/support/host.rs`, `realm_room`), with the readings only the library
    /// has: after a collection, the charged reading is the base (`bytes`); the most `run` holds
    /// above it at once is `peak` (the accounting's high-water mark), and the steps it spends are
    /// `steps`. A test that fits a budget to its realm runs the work once with no budget first
    /// (the run that grows an arena or the atom table once where the realm leaves it full), then
    /// reads its need here and takes both ends of its sweep from `peak`, so that a realm that
    /// grows moves the base and no bar (story
    /// `the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`).
    pub(crate) fn room_of<T>(
        agent: &mut Agent<NoHooks>,
        run: impl FnOnce(&mut Agent<NoHooks>) -> T,
    ) -> (T, Room) {
        if let Err(error) = agent.collect() {
            panic!("the collection answered {error:?}");
        }
        let bytes = agent.heap.accounting.used();
        let steps = agent.steps;
        agent.heap.accounting.reset_high_water();
        let answer = run(agent);
        let room = Room {
            bytes,
            peak: agent.heap.accounting.high_water().saturating_sub(bytes),
            steps: agent.steps.saturating_sub(steps),
        };
        (answer, room)
    }

    /// A reading of [`room_of`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct Room {
        /// The charged reading after the collection: the base of a limit.
        pub(crate) bytes: u64,
        /// The most bytes the run held above `bytes` at once.
        pub(crate) peak: u64,
        /// The steps the run spent.
        pub(crate) steps: u64,
    }
}

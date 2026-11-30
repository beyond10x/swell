#![forbid(unsafe_code)]
//! The host interface of swell as a [`ConformanceTarget`]: one function per command of
//! `spec/domains/host.yaml` that the engine has an entry point for, each turning the model's input
//! into one call of the interface and the interface's answer into the model's outcome, error and
//! events.
//!
//! | command | the call | outcomes the call answers |
//! |---|---|---|
//! | `CreateAgent` | `Agent::new(host, limits, seeds)` | `created` |
//! | `CreateRealm` | `Agent::create_realm(None, None)` | `created`, `faulted` |
//! | `ParseScript` | `Agent::parse_script(realm, Source::Utf8(text), None)` | `parsed`, `parse-failed`, `memory-budget`, `foreign-realm`, `faulted` |
//! | `EvaluateScript` | `Agent::evaluate_script(script)` | `completed`, `threw`, `step-budget`, `memory-budget`, `interrupted`, `engine-fault`, `faulted` |
//! | `PerformMicrotaskCheckpoint` | `Agent::perform_microtask_checkpoint()` | `drained`, `step-budget`, `memory-budget`, `interrupted`, `engine-fault`, `faulted` |
//! | `Interrupt` | `InterruptHandle::interrupt` on `Agent::interrupt_handle()` | `set` |
//! | `Collect` | `Agent::collect()` | `collected`, `engine-fault`, `faulted` |
//! | `ParseModule` | `Agent::parse_module(realm, Source::Utf8(text), None)` | `parsed`, `parse-failed`, `memory-budget`, `faulted` |
//! | `LoadRequestedModules` | `Agent::load_requested_modules(module, None)` | `loaded`, `loading`, `already-loaded`, `faulted` |
//! | `FinishLoadingImportedModule` | `Agent::finish_loading_imported_module(request, result)` | `finished`, `failed`, `faulted` |
//! | `LinkModule` | `Agent::link(module)` | `linked`, `already-linked`, `threw`, `memory-budget`, `faulted` |
//! | `EvaluateModule` | `Agent::evaluate_module(module)` | `evaluated`, `waiting`, `already-evaluated`, `not-linked`, `faulted` |
//!
//! The module commands answer by the module's [[Status]] (`Agent::module_status`), read before
//! and after the call: `LoadRequestedModules` on a module that was not `New` is
//! `already-loaded`, one that left it `Unlinked` is `loaded`, and one that left it `New` with the
//! graph's promise pending is `loading`; `LinkModule`'s `Normal` is `linked` for a module that
//! was `Unlinked` and `already-linked` for one past it; `EvaluateModule`'s `Normal` is
//! `already-evaluated` for a module that was `EvaluatingAsync` or `Evaluated`, and for a
//! `Linked` one `waiting` or `evaluated` by the status it left. The interface's other answers
//! map to the model's outcomes so: `Err(Faulted)` is `faulted`, link's `Throw` is `threw`, a
//! `Terminated(MemoryBudget)` of link is `memory-budget`, and evaluate's
//! `Err(ModuleStatus { found: New | Unlinked })` is `not-linked` with that status.
//!
//! Four commands the engine issues itself are awaited, never invoked: the hooks
//! `host_enqueue_promise_job` (`HostEnqueuePromiseJob`, `enqueued`),
//! `host_promise_rejection_tracker` (`HostPromiseRejectionTracker`, `tracked`) and
//! `host_load_imported_module` (`HostLoadImportedModule`, `requested`), and the settling of a
//! module that waits on a top-level `await` (`AsyncModuleExecutionSettled`, `settled`). The
//! [`ConformanceHost`] of each agent records every call of the three hooks with its realm, its
//! operation or its `LoadRequest`, in the agent's own host value; an await of one of them on an
//! agent answers the first call of that hook the agent recorded and no await has answered yet,
//! so the calls are answered in the order the engine made them. An await of one of the first
//! two that no recorded call answers is `unsupported`: the engine runs only inside a command, so
//! a hook it did not call by then is never called for that await. An await of
//! `HostLoadImportedModule` that no recorded call answers is the runner's `NotIssued`; the
//! request an await answered is kept under a new `load_id` until `FinishLoadingImportedModule`
//! moves it into the interface, with no walk of the loader running, so the graph goes on loading
//! before the finish returns (HOST-59). `AsyncModuleExecutionSettled` is read after a checkpoint
//! the target makes with its [`Checkpoint`] once `evaluate_module` has returned (a checkpoint
//! made inside it takes no job, HOST-225): `settled` when the module `EvaluateModule` answered
//! `waiting` for reads `Evaluated`, and `NotIssued` otherwise, as for a module that never waited.
//!
//! The model's identities are the target's: each scenario keeps its agents by `agent_id`, and
//! the `Realm`, `Script` and `Module` values the interface returned and the `LoadRequest`s the
//! hook was handed by `realm_id`, `script_id`, `module_id` and `load_id`, each with the agent
//! that made it (the model's `Agent` owns its realms, `realms` via `agent_id`). An identity the
//! scenario holds no value for is the model's `NotHeld` (`no-agent`, `no-realm`, `no-script`,
//! `no-module`, `no-load`), answered here without a call, since the interface has no identity
//! that names nothing; so is a load finished before, whose request the interface took. A module
//! or a load the scenario holds, named with another agent than the one that made it, is no
//! `NotHeld`: the model's `Module` and `ModuleLoad` have no agent (below). Each module
//! `ParseModule` makes carries its `module_id` as its [[HostDefined]], so that the load hook
//! records the identity of a request's referrer while the walk runs. An identity the target
//! makes is a UUID of version 4 form, numbered in the scenario.
//!
//! What the target answers `unsupported`, with its reason, never as a pass:
//!
//! - the two commands without an entry point yet, the hooks `HostEnqueueGenericJob` and
//!   `HostEnqueueTimeoutJob` (slice 14);
//! - an await of one of the first two hooks the engine did not call (above);
//! - an answer of the interface the model has no outcome for, each an `UNMAPPED:` marker of the
//!   model: `Err(ForeignHandle)` for a script of another agent (HOST-45, HOST-48) and for a
//!   realm of another agent in `ParseModule` (HOST-31), a `create_realm` that ends in `Throw` or
//!   `Terminated` (HOST-12, HOST-41, HOST-71), a parse that ends in `Terminated(EngineFault)`
//!   (HOST-71), a module command that ends in a `Terminated` the model states no outcome for
//!   (HOST-70, HOST-75, HOST-76), `Err(ModuleStatus { found: New })` of link (HOST-42), a status
//!   `Linking` or `Evaluating` (HOST-74, HOST-98), `Err(ModuleTerminated)` (HOST-74), a graph's
//!   promise rejected by the load (HOST-58, HOST-61), a module or a load the scenario holds
//!   named with another agent, and a finish with a module of another agent (HOST-153), a finish
//!   the interface hands back for a module mismatch or a JSON request (HOST-63, HOST-64), and a
//!   load requested by `import()` (HOST-65, HOST-66);
//! - a parse the parser of this slice refuses as a construct of a later slice (a `SyntaxError`
//!   whose message is a `swell_syntax::MessageKind::Refusal`): the source is a Script or a
//!   Module all the same, so the refusal is not the model's `parse-failed`;
//! - a forced outcome the scenario gives the engine no means to reach.
//!
//! A forced outcome is otherwise reached for real, never injected into the answer. The target
//! accepts the force and runs the call on the scenario's own input, and reports what the engine
//! answered, so that an engine that does not reach the outcome fails the scenario: `ParseScript`'s
//! `parse-failed` (a source that is no Script), `EvaluateScript`'s `threw`, `step-budget` and
//! `memory-budget` (a source and limits that reach them) and `interrupted` (the scenario's
//! `Interrupt` before the run; HOST-92). `PerformMicrotaskCheckpoint`'s `step-budget` and
//! `memory-budget` are reached by the jobs the scenario's scripts queued, and its `interrupted`
//! through the scenario's `Interrupt` on the agent (HOST-198); a checkpoint forced to the first
//! two on an empty queue, or to the third on an agent no `Interrupt` of the scenario was made
//! on, has no means to reach them and is unsupported. `Collect`'s `engine-fault` is reached
//! through the interface's own test switch, the feature `fault-injection`
//! (`Agent::inject_fault`, HOST-71). The module commands' forced outcomes are reached by the
//! scenario's own input as well: `ParseModule`'s `parse-failed` (a source that is no Module),
//! `LoadRequestedModules`' `loaded` (a graph whose requests are all loaded), `LinkModule`'s
//! `threw` and `memory-budget` (an import that does not resolve, limits that reach the budget)
//! and `EvaluateModule`'s `waiting` (a top-level `await`); a forced `faulted` of
//! `LoadRequestedModules`, `LinkModule` or `EvaluateModule` is reached by an agent the
//! scenario's commands faulted, and is unsupported on an agent they did not. Unsupported stay
//! the `memory-budget` of `ParseScript` and `ParseModule` (the target makes no limits and no
//! source of its own, and no scenario's parse passes its budget) and the `engine-fault` of
//! `EvaluateScript` and `PerformMicrotaskCheckpoint` (the fault switch has no point at either).
//!
//! How the `Interrupt` command sets the flag is the target's [`Interrupter`]:
//! [`sets_the_flag`] in the target of [`shipped`](crate::shipped), a function that does nothing
//! in the planted-defect test. How `PerformMicrotaskCheckpoint` runs the queue is its
//! [`Checkpoint`]: [`runs_the_queue`] in the shipped target, one that answers `Normal` without
//! running a job in the planted-defect test. How `LinkModule` links is its [`Linker`]:
//! [`links_the_graph`] in the shipped target, one that answers `Normal` without linking in the
//! planted-defect test.
//!
//! Every agent runs on the thread [`run`](crate::run) makes, of [`STACK_BYTES`]; an agent whose
//! `Limits::min_stack_bytes()` is more is not created (HOST-17).

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::str::FromStr;

use ess_conformance::scenario::{CommandRef, ErrorRef, EventRef, OutcomeRef};
use ess_conformance::target::{
    AwaitAnswer, AwaitRequest, ConformanceTarget, DeclaredErrorValue, EventObservationRequest,
    ExternalOutcomeControl, ImplementationIdentity, ObservedEvent, RedeliveryRequest,
    ScenarioContext, SemanticCommandRequest, SemanticCommandResult, SemanticViewRequest,
    SemanticViewResult, TargetError,
};
use ess_domain::command::OutcomeName;
use ess_primitives::ids::CorrelationId;
use ess_primitives::node::Node;
use swell::{
    Agent, AgentState, CheckpointReport, Cx, ErrorKind, FaultPoint, FinishError, FinishErrorKind,
    HookCx, Host, HostData, HostDefined, HostError, InterruptHandle, Job, LoadRequest, Module,
    ModuleStatus, ObjectRef, Outcome, Parsed, PromiseState, PropertyKey, Realm, RealmRef, Referrer,
    RejectionOperation, Root, Script, Source, Termination, Tracer, Value,
};
use swell_syntax::{MessageKind, message_kind};

use crate::values::{self, Input};

/// The stack, in bytes, of the thread every scenario runs on: 64 MiB. The limits of every
/// `CreateAgent` of the suite (1,000 parser levels, 256 re-entries) need 10,059,520 bytes by
/// `Limits::min_stack_bytes()`.
pub const STACK_BYTES: usize = 64 * 1024 * 1024;

/// How the target sets an agent's interrupt flag for the `Interrupt` command.
pub type Interrupter = fn(&InterruptHandle);

/// The interface's own: `InterruptHandle::interrupt`.
pub fn sets_the_flag(handle: &InterruptHandle) {
    handle.interrupt();
}

/// How the target performs an agent's microtask checkpoint for `PerformMicrotaskCheckpoint`.
pub type Checkpoint =
    fn(&mut Agent<ConformanceHost>) -> Result<Outcome<CheckpointReport>, HostError>;

/// The interface's own: `Agent::perform_microtask_checkpoint`.
pub fn runs_the_queue(
    agent: &mut Agent<ConformanceHost>,
) -> Result<Outcome<CheckpointReport>, HostError> {
    agent.perform_microtask_checkpoint()
}

/// How the target links a module for `LinkModule`.
pub type Linker = fn(&mut Agent<ConformanceHost>, &Module) -> Result<Outcome<()>, HostError>;

/// The interface's own: `Agent::link`.
pub fn links_the_graph(
    agent: &mut Agent<ConformanceHost>,
    module: &Module,
) -> Result<Outcome<()>, HostError> {
    agent.link(module)
}

/// The host of every agent the target creates. It records each call of the three hooks the
/// model states as commands the engine issues, in the order the engine made them; a promise job
/// stays in the agent's queue, as the hook's default leaves it, and a module load is kept with
/// its `LoadRequest` and the identity of its referrer, which no hook call finishes: the
/// scenario's `FinishLoadingImportedModule` does. It supports the import attribute `type`
/// (HostGetSupportedImportAttributes), so that a request with `type: "json"` reaches the hook
/// (`story:json-modules`); a request with any other key rejects its graph (HOST-58). A generic,
/// timeout or cleanup job the engine hands it is dropped (slices 14 and 16), and the clock reads
/// the epoch.
#[derive(Default)]
pub struct ConformanceHost {
    /// Every call of a recorded hook no await has answered yet, oldest first.
    issued: Vec<Issued>,
    /// Every request of `host_load_imported_module` no await has answered yet, oldest first.
    loads: Vec<Recorded>,
}

/// One request of `host_load_imported_module`, with what its await answers read at the hook
/// call, so that the await makes no call into the agent (a faulted agent answers none).
struct Recorded {
    /// The `module_id` of a module referrer, read from the [[HostDefined]] `ParseModule` gave
    /// it; `None` for a referrer the target did not parse, or a script or a realm (`import()`).
    referrer: Option<String>,
    request: LoadRequest,
}

/// The [[HostDefined]] of every module `ParseModule` makes: its `module_id`, read back by the
/// load hook from the request's referrer.
struct ModuleName(String);

impl HostData for ModuleName {
    fn trace(&self, _tracer: &mut Tracer<'_>) {}
}

/// The `module_id` the [[HostDefined]] `host_defined` of a module names, if the target gave it.
fn module_name(host_defined: Option<HostDefined>) -> Option<String> {
    let host_defined = host_defined?;
    let data: &dyn HostData = &*host_defined;
    let data: &dyn Any = data;
    data.downcast_ref::<ModuleName>().map(|name| name.0.clone())
}

/// One call of a hook the model states as a command the engine issues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Issued {
    /// `host_enqueue_promise_job` with the job's realm or none (`HostEnqueuePromiseJob`).
    PromiseJob(Option<RealmRef>),
    /// `host_promise_rejection_tracker` with its operation (`HostPromiseRejectionTracker`).
    RejectionTracker(RejectionOperation),
}

/// Which recorded hook an await asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hook {
    PromiseJob,
    RejectionTracker,
}

impl Issued {
    fn hook(self) -> Hook {
        match self {
            Self::PromiseJob(_) => Hook::PromiseJob,
            Self::RejectionTracker(_) => Hook::RejectionTracker,
        }
    }
}

impl ConformanceHost {
    /// The oldest call of `hook` no await has answered yet, now answered.
    fn take(&mut self, hook: Hook) -> Option<Issued> {
        let index = self.issued.iter().position(|call| call.hook() == hook)?;
        Some(self.issued.remove(index))
    }

    /// The index of the oldest request of a module referrer no await has answered yet. A
    /// request of `import()`, whose referrer is a script or a realm, the model does not state
    /// (`swell.host.ModuleLoad`, `UNMAPPED:`, HOST-65, HOST-66): it stays here unanswered.
    fn next_load(&self) -> Option<usize> {
        self.loads
            .iter()
            .position(|recorded| matches!(recorded.request.referrer(), Referrer::Module(_)))
    }
}

impl Host for ConformanceHost {
    const SUPPORTED_IMPORT_ATTRIBUTES: &'static [&'static str] = &["type"];

    /// HostEnqueuePromiseJob: recorded with the job's realm; the job stays in the agent's queue.
    fn host_enqueue_promise_job(cx: &mut HookCx<'_, Self>, realm: Option<RealmRef>) {
        cx.host_mut().issued.push(Issued::PromiseJob(realm));
    }

    /// HostPromiseRejectionTracker: recorded with its operation. The promise is an engine value
    /// the model does not hold (`spec/domains/host.yaml`, the `UNMAPPED:` marker of the command).
    fn host_promise_rejection_tracker(
        cx: &mut HookCx<'_, Self>,
        _promise: ObjectRef,
        operation: RejectionOperation,
    ) {
        cx.host_mut()
            .issued
            .push(Issued::RejectionTracker(operation));
    }

    fn host_enqueue_generic_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}

    fn host_enqueue_timeout_job(_cx: &mut HookCx<'_, Self>, _job: Job, _milliseconds: f64) {}

    fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}

    /// HostLoadImportedModule: the request kept for an await and the scenario's finish, with
    /// the `module_id` of its referrer, read now while the walk runs on an alive agent.
    fn host_load_imported_module(cx: &mut HookCx<'_, Self>, request: LoadRequest) {
        let referrer = match request.referrer() {
            Referrer::Module(module) => cx.module_host_defined(module).ok().and_then(module_name),
            Referrer::Script(_) | Referrer::Realm(_) => None,
        };
        cx.host_mut().loads.push(Recorded { referrer, request });
    }

    fn host_system_utc_epoch_nanoseconds(_cx: &mut HookCx<'_, Self>, _global: ObjectRef) -> i128 {
        0
    }
}

/// A forced outcome the target arranges through a control of the interface before the next
/// invocation of its command; every other one it accepts is reached by the call itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Forced {
    /// `Collect`'s `engine-fault`: the fault switch is set at `collect` before the call.
    CollectFault,
    /// `PerformMicrotaskCheckpoint`'s `step-budget` or `memory-budget`: reached by the queued
    /// jobs, so unsupported on an empty queue.
    CheckpointBudget,
    /// `PerformMicrotaskCheckpoint`'s `interrupted`: reached through the scenario's `Interrupt`,
    /// so unsupported on an agent no `Interrupt` of the scenario was made on.
    CheckpointInterrupt,
    /// `faulted` of `LoadRequestedModules`, `LinkModule` or `EvaluateModule`: reached on an
    /// agent the scenario's commands faulted, so unsupported on an alive one.
    ModuleFaulted(ModuleCommand),
}

/// A module command a forced `faulted` belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModuleCommand {
    Load,
    Link,
    Evaluate,
}

impl ModuleCommand {
    /// The command of the model.
    fn name(self) -> &'static str {
        match self {
            Self::Load => "swell.host.LoadRequestedModules",
            Self::Link => "swell.host.LinkModule",
            Self::Evaluate => "swell.host.EvaluateModule",
        }
    }

    /// The module command `command` names.
    fn of(command: &str) -> Option<Self> {
        [Self::Load, Self::Link, Self::Evaluate]
            .into_iter()
            .find(|candidate| candidate.name() == command)
    }
}

/// A value of the interface and the agent that made it.
struct Held<T> {
    agent: String,
    value: T,
}

/// One scenario's agents and the values the interface returned, by the model's identities.
#[derive(Default)]
struct Scenario {
    agents: BTreeMap<String, Agent<ConformanceHost>>,
    realms: BTreeMap<String, Held<Realm>>,
    scripts: BTreeMap<String, Held<Script>>,
    modules: BTreeMap<String, Held<Module>>,
    /// The requests an await of `HostLoadImportedModule` answered and no finish took yet.
    loads: BTreeMap<String, Held<LoadRequest>>,
    /// The loads a finish took, which the model keeps as rows in state `Finished` or `Failed`.
    finished: BTreeSet<String>,
    /// The modules `EvaluateModule` answered `waiting` for and no await of
    /// `AsyncModuleExecutionSettled` answered yet.
    settling: BTreeSet<String>,
    /// Identities made so far in this scenario.
    made: u64,
    forced: Option<Forced>,
    /// The agents the scenario's `Interrupt` was made on.
    interrupted: BTreeSet<String>,
    /// Every event the scenario's commands published, in order.
    published: Vec<ObservedEvent>,
}

impl Scenario {
    /// A new identity for an `AgentId` (kind 1), `RealmId` (2), `ScriptId` (3), `JobId` (4),
    /// `ModuleId` (5) or `ModuleLoadId` (6).
    fn identity(&mut self, kind: u32) -> String {
        let identity = self.next_identity(kind);
        self.made += 1;
        identity
    }

    /// The identity the next [`identity`](Self::identity) of `kind` makes, not made yet.
    fn next_identity(&self, kind: u32) -> String {
        format!(
            "{kind:08x}-0000-4000-8000-{:012x}",
            self.made.saturating_add(1)
        )
    }

    /// The agent `agent_id` names.
    fn agent(&mut self, agent_id: &str) -> Option<&mut Agent<ConformanceHost>> {
        self.agents.get_mut(agent_id)
    }

    /// The forced outcome, taken when it is `forced`; another stays for its own command.
    fn take(&mut self, forced: Forced) -> bool {
        if self.forced == Some(forced) {
            self.forced = None;
            return true;
        }
        false
    }

    /// The forced outcome of `PerformMicrotaskCheckpoint`, taken; another stays for its own
    /// command.
    fn take_checkpoint(&mut self) -> Option<Forced> {
        let forced = self.forced?;
        if matches!(
            forced,
            Forced::CheckpointBudget | Forced::CheckpointInterrupt
        ) {
            self.forced = None;
            return Some(forced);
        }
        None
    }
}

/// A step the engine took for an await: its answer and the input it issued the command with.
type Step = (Answer, BTreeMap<String, Node>);

/// A command's answer: its branch, the declared error it carries and the events it published,
/// each with its payload.
struct Answer {
    outcome: &'static str,
    error: Option<DeclaredErrorValue>,
    events: Vec<(&'static str, Vec<(&'static str, Node)>)>,
}

impl Answer {
    /// A branch that publishes `events`.
    fn took(outcome: &'static str, events: Vec<(&'static str, Vec<(&'static str, Node)>)>) -> Self {
        Self {
            outcome,
            error: None,
            events,
        }
    }

    /// A branch that carries the declared error `error` with `fields`, and publishes nothing.
    fn refused(
        outcome: &'static str,
        error: &str,
        fields: Vec<(&'static str, Node)>,
    ) -> Result<Self, TargetError> {
        let mut value = DeclaredErrorValue::new(named::<ErrorRef>(error)?);
        for (field, node) in fields {
            value = value.with(field, node);
        }
        Ok(Self {
            outcome,
            error: Some(value),
            events: Vec::new(),
        })
    }

    /// The model's `NotHeld`: no value of the scenario has this identity.
    fn not_held(outcome: &'static str) -> Result<Self, TargetError> {
        Self::refused(outcome, "swell.host.NotHeld", Vec::new())
    }

    /// The model's `Faulted`: `Err(HostError::Faulted)` from the agent `agent_id`.
    fn faulted(agent_id: &str) -> Result<Self, TargetError> {
        Self::refused(
            "faulted",
            "swell.host.Faulted",
            vec![("agent_id", values::text(agent_id))],
        )
    }

    /// `RunTerminated` of the agent `agent_id` for `termination`, as the branch the model
    /// names for it.
    fn terminated(agent_id: &str, termination: Termination) -> Self {
        let (outcome, reason) = match termination {
            Termination::StepBudget => ("step-budget", "StepBudget"),
            Termination::MemoryBudget => ("memory-budget", "MemoryBudget"),
            Termination::Interrupted => ("interrupted", "Interrupted"),
            Termination::EngineFault => ("engine-fault", "EngineFault"),
        };
        Self::took(
            outcome,
            vec![(
                "swell.host.RunTerminated",
                vec![
                    ("agent_id", values::text(agent_id)),
                    ("reason", values::text(reason)),
                ],
            )],
        )
    }
}

/// `name` as the reference type `T`, or an adapter failure.
fn named<T: FromStr>(name: &str) -> Result<T, TargetError>
where
    T::Err: std::fmt::Display,
{
    name.parse().map_err(|error: T::Err| {
        TargetError::unavailable(format!("naming `{name}`"), error.to_string())
    })
}

/// A call on the agent `agent_id` that the interface answered with a `HostError` the model has
/// no branch for; `value` names the realm or script of the call and the agent that made it.
fn host_error<T>(
    call: &str,
    agent_id: &str,
    value: (&str, &Held<T>),
    error: HostError,
) -> TargetError {
    let (id, held) = value;
    match error {
        HostError::ForeignHandle => TargetError::unsupported(
            format!(
                "`{call}` on the agent `{agent_id}` with `{id}`, made by the agent `{}`",
                held.agent
            ),
            "the interface answers Err(ForeignHandle) for a script of another agent (HOST-45, \
             HOST-48), and the model states no outcome for it (`UNMAPPED:` at \
             `swell.host.EvaluateScript`: a script of another agent than the one called)",
        ),
        other => unexpected(call, other),
    }
}

/// A call the interface answered with a `HostError` that no value the scenario holds explains.
fn unexpected(call: &str, error: HostError) -> TargetError {
    TargetError::unavailable(
        format!("`{call}`"),
        format!(
            "the interface answered Err({error:?}) for values the scenario holds, and the model \
             has no outcome for it"
        ),
    )
}

/// The command whose `module_id` is optional.
const FINISH: &str = "swell.host.FinishLoadingImportedModule";

/// The slice that brings an entry point for a command of the model the engine does not have yet.
fn later_slice(command: &str) -> Option<&'static str> {
    Some(match command.strip_prefix("swell.host.")? {
        "HostEnqueueGenericJob" | "HostEnqueueTimeoutJob" => "slice 14 (generic and timeout jobs)",
        _ => return None,
    })
}

/// Whether the engine issues `command` itself, so that a scenario awaits it.
fn engine_issued(command: &str) -> bool {
    recorded_hook(command).is_some()
        || matches!(
            command,
            "swell.host.HostLoadImportedModule" | "swell.host.AsyncModuleExecutionSettled"
        )
}

/// `ModuleStatusChanged` of the module `module_id` to `status`.
fn status_changed(
    module_id: &str,
    status: &'static str,
) -> (&'static str, Vec<(&'static str, Node)>) {
    (
        "swell.host.ModuleStatusChanged",
        vec![
            ("module_id", values::text(module_id)),
            ("status", values::text(status)),
        ],
    )
}

/// The model's name of a [[Status]] a command leaves a module in.
fn status_name(status: ModuleStatus) -> &'static str {
    match status {
        ModuleStatus::New => "New",
        ModuleStatus::Unlinked => "Unlinked",
        ModuleStatus::Linking => "Linking",
        ModuleStatus::Linked => "Linked",
        ModuleStatus::Evaluating => "Evaluating",
        ModuleStatus::EvaluatingAsync => "EvaluatingAsync",
        ModuleStatus::Evaluated => "Evaluated",
    }
}

/// A module command whose call answered a [[Status]] the model has no state for: `linking` and
/// `evaluating` hold only inside one call, and a module a terminated evaluation left stays
/// `evaluating` (`swell.host.Module`, `UNMAPPED:`, HOST-74, HOST-98).
fn status_unmapped(command: &str, status: ModuleStatus) -> TargetError {
    TargetError::unsupported(
        format!("`{command}` of a module whose [[Status]] is {status:?}"),
        "the model has no state `linking` or `evaluating`: both hold only inside one call, and a \
         module a terminated evaluation cut stays `evaluating` (`UNMAPPED:` at \
         `swell.host.Module`, HOST-74, HOST-98)",
    )
}

/// A module command that ended in `Terminated(termination)`, which the model states no outcome
/// for; `why` names the marker that carries it.
fn termination_unmapped(command: &str, termination: Termination, why: &str) -> TargetError {
    TargetError::unsupported(
        format!("`{command}` that ends in Terminated({termination:?})"),
        format!("the model states no outcome for it: {why}"),
    )
}

/// The hook a command the engine issues names, for the two hooks the target records.
fn recorded_hook(command: &str) -> Option<Hook> {
    match command {
        "swell.host.HostEnqueuePromiseJob" => Some(Hook::PromiseJob),
        "swell.host.HostPromiseRejectionTracker" => Some(Hook::RejectionTracker),
        _ => None,
    }
}

/// The swell host interface as a conformance target: a fresh set of agents per scenario.
pub struct SwellTarget {
    identity: ImplementationIdentity,
    interrupter: Interrupter,
    checkpoint: Checkpoint,
    linker: Linker,
    scenario: RefCell<Option<Scenario>>,
}

impl SwellTarget {
    /// A target named `identity` that sets an interrupt flag with `interrupter` and performs a
    /// checkpoint with [`runs_the_queue`]. It runs agents on the calling thread, which must have
    /// [`STACK_BYTES`]; [`run`](crate::run) makes it.
    pub fn new(identity: ImplementationIdentity, interrupter: Interrupter) -> Self {
        Self {
            identity,
            interrupter,
            checkpoint: runs_the_queue,
            linker: links_the_graph,
            scenario: RefCell::new(None),
        }
    }

    /// The same target, performing a checkpoint with `checkpoint`.
    #[must_use]
    pub fn with_checkpoint(self, checkpoint: Checkpoint) -> Self {
        Self { checkpoint, ..self }
    }

    /// The same target, linking a module with `linker`.
    #[must_use]
    pub fn with_linker(self, linker: Linker) -> Self {
        Self { linker, ..self }
    }

    /// `f` on the open scenario.
    fn with<T>(
        &self,
        f: impl FnOnce(&mut Scenario) -> Result<T, TargetError>,
    ) -> Result<T, TargetError> {
        let mut open = self.scenario.borrow_mut();
        let scenario = open.as_mut().ok_or_else(|| {
            TargetError::unavailable("reaching the scenario", "no scenario is open")
        })?;
        f(scenario)
    }

    /// One command of the model, as one call of the interface.
    fn issue(
        &self,
        scenario: &mut Scenario,
        command: &str,
        input: &BTreeMap<String, Node>,
    ) -> Result<Answer, TargetError> {
        // `FinishLoadingImportedModule`'s `module_id` is optional: absent or null, it is no
        // module, and the field is not read.
        let finish_with = match input.get("module_id") {
            Some(Node::Null) if command == FINISH => {
                let mut without = input.clone();
                without.remove("module_id");
                Some(without)
            }
            _ => None,
        };
        let fields = finish_with.as_ref().unwrap_or(input);
        let with_module = fields.contains_key("module_id");
        let mut input = Input::new(command, fields);
        let answer = match command {
            "swell.host.CreateAgent" => create_agent(scenario, &mut input),
            "swell.host.CreateRealm" => create_realm(scenario, &mut input),
            "swell.host.ParseScript" => parse_script(scenario, &mut input),
            "swell.host.EvaluateScript" => self.evaluate_script(scenario, &mut input),
            "swell.host.PerformMicrotaskCheckpoint" => {
                self.perform_microtask_checkpoint(scenario, &mut input)
            }
            "swell.host.Interrupt" => self.interrupt(scenario, &mut input),
            "swell.host.Collect" => collect(scenario, &mut input),
            "swell.host.ParseModule" => parse_module(scenario, &mut input),
            "swell.host.LoadRequestedModules" => load_requested_modules(scenario, &mut input),
            FINISH => finish_loading_imported_module(scenario, &mut input, with_module),
            "swell.host.LinkModule" => self.link_module(scenario, &mut input),
            "swell.host.EvaluateModule" => evaluate_module(scenario, &mut input),
            other => {
                return Err(TargetError::unsupported(
                    format!("invoking `{other}`"),
                    if let Some(slice) = later_slice(other) {
                        format!("the engine has no entry point for `{other}`; {slice} brings it")
                    } else if engine_issued(other) {
                        format!("the engine issues `{other}` itself; a scenario awaits it")
                    } else {
                        format!("the model has no command `{other}`")
                    },
                ));
            }
        }?;
        input.finish()?;
        Ok(answer)
    }

    /// `PerformMicrotaskCheckpoint`: the target's [`Checkpoint`] on the agent, its `Outcome` as
    /// the branch the model names for it: `Normal` is `drained`, `Terminated(reason)` the branch
    /// of the reason with `RunTerminated`, `Err(Faulted)` is `faulted` (HOST-79, HOST-77). A
    /// forced `step-budget` or `memory-budget` on an empty queue, or a forced `interrupted` on an
    /// agent no `Interrupt` of the scenario was made on, gives the engine no means to reach it,
    /// and is unsupported before the call.
    fn perform_microtask_checkpoint(
        &self,
        scenario: &mut Scenario,
        input: &mut Input<'_>,
    ) -> Result<Answer, TargetError> {
        let agent_id = input.text("agent_id")?;
        let forced = scenario.take_checkpoint();
        let interrupted = scenario.interrupted.contains(&agent_id);
        let Some(agent) = scenario.agent(&agent_id) else {
            return Answer::not_held("no-agent");
        };
        match forced {
            Some(Forced::CheckpointBudget) if matches!(agent.pending_microtasks(), Ok(0)) => {
                return Err(TargetError::unsupported(
                    "`swell.host.PerformMicrotaskCheckpoint` forced to a budget on an empty queue",
                    "a checkpoint that finds the queue empty takes nothing off, spends no step and \
                     allocates nothing (HOST-193), and the scenario's scripts queued no job",
                ));
            }
            Some(Forced::CheckpointInterrupt) if !interrupted => {
                return Err(TargetError::unsupported(
                    "`swell.host.PerformMicrotaskCheckpoint` forced to `interrupted`",
                    "the target sets the interrupt handle only for the scenario's `Interrupt`, \
                     and none was made on this agent (HOST-198)",
                ));
            }
            _ => {}
        }
        match (self.checkpoint)(agent) {
            Err(HostError::Faulted) => Answer::faulted(&agent_id),
            Err(error) => Err(unexpected("swell.host.PerformMicrotaskCheckpoint", error)),
            Ok(Outcome::Normal(_)) => Ok(Answer::took(
                "drained",
                vec![(
                    "swell.host.MicrotaskCheckpointPerformed",
                    vec![("agent_id", values::text(&agent_id))],
                )],
            )),
            Ok(Outcome::Terminated(termination)) => Ok(Answer::terminated(&agent_id, termination)),
            Ok(Outcome::Throw(_)) => Err(TargetError::unavailable(
                "`swell.host.PerformMicrotaskCheckpoint`",
                "the checkpoint answered Throw, which it never answers: an entry's throw stays \
                 inside the entry",
            )),
        }
    }

    /// `EvaluateScript`: `Agent::evaluate_script`, its `Outcome` as the branch of the same name.
    /// A flag the scenario's `Interrupt` set ends the run at its start with
    /// `Terminated(Interrupted)`, and the engine clears it (HOST-92, HOST-91).
    fn evaluate_script(
        &self,
        scenario: &mut Scenario,
        input: &mut Input<'_>,
    ) -> Result<Answer, TargetError> {
        let agent_id = input.text("agent_id")?;
        let script_id = input.text("script_id")?;
        let Some(script) = scenario.scripts.remove(&script_id) else {
            return Answer::not_held("no-script");
        };
        let answered = match scenario.agent(&agent_id) {
            None => Answer::not_held("no-agent"),
            Some(agent) => match agent.evaluate_script(&script.value) {
                Err(HostError::Faulted) => Answer::faulted(&agent_id),
                Err(error) => Err(host_error(
                    "swell.host.EvaluateScript",
                    &agent_id,
                    (&script_id, &script),
                    error,
                )),
                Ok(Outcome::Normal(_)) => Ok(Answer::took(
                    "completed",
                    vec![(
                        "swell.host.ScriptCompleted",
                        vec![("script_id", values::text(&script_id))],
                    )],
                )),
                Ok(Outcome::Throw(_)) => Ok(Answer::took(
                    "threw",
                    vec![(
                        "swell.host.ScriptThrew",
                        vec![("script_id", values::text(&script_id))],
                    )],
                )),
                Ok(Outcome::Terminated(termination)) => {
                    Ok(Answer::terminated(&agent_id, termination))
                }
            },
        };
        scenario.scripts.insert(script_id, script);
        answered
    }

    /// `Interrupt`: the agent's interrupt handle, set with the target's [`Interrupter`]. A store
    /// that answers nothing, for an alive and a faulted agent alike.
    fn interrupt(
        &self,
        scenario: &mut Scenario,
        input: &mut Input<'_>,
    ) -> Result<Answer, TargetError> {
        let agent_id = input.text("agent_id")?;
        let Some(agent) = scenario.agent(&agent_id) else {
            return Answer::not_held("no-agent");
        };
        (self.interrupter)(&agent.interrupt_handle());
        scenario.interrupted.insert(agent_id);
        Ok(Answer::took("set", Vec::new()))
    }

    /// `LinkModule`: the target's [`Linker`] on the module. `Normal` is `linked` for a module
    /// that was `Unlinked` and `already-linked` for one past it; `Throw` is `threw` (HOST-40)
    /// and `Terminated(MemoryBudget)` `memory-budget`, both refusals that leave the module
    /// unlinked (HOST-75).
    fn link_module(
        &self,
        scenario: &mut Scenario,
        input: &mut Input<'_>,
    ) -> Result<Answer, TargetError> {
        let agent_id = input.text("agent_id")?;
        let module_id = input.text("module_id")?;
        let command = ModuleCommand::Link.name();
        let (agent, module) =
            match module_call(scenario, ModuleCommand::Link, &agent_id, &module_id)? {
                Call::Made(agent, module) => (agent, module),
                Call::Answered(answer) => return Ok(answer),
            };
        let before = match agent.module_status(module) {
            Err(HostError::Faulted) => return Answer::faulted(&agent_id),
            Err(error) => return Err(unexpected(command, error)),
            Ok(status) => status,
        };
        match (self.linker)(agent, module) {
            Err(HostError::Faulted) => Answer::faulted(&agent_id),
            Err(HostError::ModuleStatus {
                found: ModuleStatus::New,
            }) => Err(TargetError::unsupported(
                format!("`{command}` of a module whose [[Status]] is New"),
                "link answers Err(ModuleStatus { found: New }) and leaves the module as it is \
                 (HOST-42), and the model states no outcome for Link of a new module \
                 (`UNMAPPED:` at `swell.host.LinkModule`)",
            )),
            Err(HostError::ModuleStatus { found }) => Err(status_unmapped(command, found)),
            Err(error) => Err(unexpected(command, error)),
            Ok(Outcome::Normal(())) => match before {
                ModuleStatus::Unlinked => Ok(Answer::took(
                    "linked",
                    vec![status_changed(&module_id, "Linked")],
                )),
                ModuleStatus::Linked | ModuleStatus::EvaluatingAsync | ModuleStatus::Evaluated => {
                    Ok(Answer::took("already-linked", Vec::new()))
                }
                other => Err(TargetError::unavailable(
                    format!("`{command}`"),
                    format!("link answered Normal for a module that was {other:?}"),
                )),
            },
            Ok(Outcome::Throw(_)) => Answer::refused("threw", "swell.host.Thrown", Vec::new()),
            Ok(Outcome::Terminated(Termination::MemoryBudget)) => Answer::refused(
                "memory-budget",
                "swell.host.Terminated",
                vec![("reason", values::text("MemoryBudget"))],
            ),
            Ok(Outcome::Terminated(termination)) => Err(termination_unmapped(
                command,
                termination,
                "a link the step budget or the interrupt ends leaves its modules unlinked \
                 (HOST-75), and an engine fault while linking is `UNMAPPED:` (HOST-157)",
            )),
        }
    }

    /// The answer to an await of `AsyncModuleExecutionSettled` on the module `module_id`:
    /// `None`, the runner's `NotIssued`, unless `EvaluateModule` answered `waiting` for it. A
    /// module still `EvaluatingAsync` gets the target's [`Checkpoint`], made after
    /// `evaluate_module` returned (HOST-225), which runs the jobs that settle it; it is
    /// `settled` when it then reads `Evaluated`, and `None` when the engine did not settle it.
    /// The model states no such checkpoint: it runs every queued promise job of the agent, a
    /// script's too, with no command of the scenario (the model runs one only at a checkpoint).
    fn awaited_settle(
        &self,
        scenario: &mut Scenario,
        module_id: &str,
    ) -> Result<Option<Step>, TargetError> {
        let Some(held) = scenario.modules.get(module_id) else {
            return Err(TargetError::unsupported(
                format!("awaiting `swell.host.AsyncModuleExecutionSettled` on `{module_id}`"),
                "the scenario holds no module of this identity, so no engine settles it",
            ));
        };
        if !scenario.settling.contains(module_id) {
            return Ok(None);
        }
        let Some(agent) = scenario.agents.get_mut(&held.agent) else {
            return Ok(None);
        };
        if matches!(
            agent.module_status(&held.value),
            Ok(ModuleStatus::EvaluatingAsync)
        ) {
            // What the checkpoint answers is read from the module's status below: a checkpoint
            // that a budget ended, or a faulted agent, leaves no `Evaluated` module.
            let _checkpoint = (self.checkpoint)(agent);
        }
        if !matches!(
            agent.module_status(&held.value),
            Ok(ModuleStatus::Evaluated)
        ) {
            return Ok(None);
        }
        let agent_id = held.agent.clone();
        scenario.settling.remove(module_id);
        let mut input = BTreeMap::new();
        input.insert("agent_id".to_owned(), values::text(&agent_id));
        input.insert("module_id".to_owned(), values::text(module_id));
        Ok(Some((
            Answer::took("settled", vec![status_changed(module_id, "Evaluated")]),
            input,
        )))
    }

    /// The answer to an await of `hook` on the agent `agent_id`: the oldest call of the hook the
    /// agent's host recorded and no await answered, as the branch, the events and the input the
    /// model states for it. `unsupported` when the scenario holds no such agent or the engine
    /// made no such call (module documentation).
    fn awaited(
        scenario: &mut Scenario,
        command: &str,
        hook: Hook,
        agent_id: &str,
    ) -> Result<(Answer, BTreeMap<String, Node>), TargetError> {
        let awaiting = || format!("awaiting `{command}` on the agent `{agent_id}`");
        let Some(agent) = scenario.agents.get_mut(agent_id) else {
            return Err(TargetError::unsupported(
                awaiting(),
                "the scenario holds no agent of this identity, so no engine issues the command \
                 on it",
            ));
        };
        let Some(call) = agent.host_mut().take(hook) else {
            return Err(TargetError::unsupported(
                awaiting(),
                format!(
                    "the engine made no call of the hook `{command}` names on this agent that an \
                     earlier await did not answer: it calls the hook only inside a command, for a \
                     promise a script made, and the scenario's commands made none"
                ),
            ));
        };
        let mut input = BTreeMap::new();
        input.insert("agent_id".to_owned(), values::text(agent_id));
        let answer = match call {
            Issued::RejectionTracker(operation) => {
                let operation = values::text(match operation {
                    RejectionOperation::Reject => "reject",
                    RejectionOperation::Handle => "handle",
                });
                input.insert("operation".to_owned(), operation.clone());
                Answer::took(
                    "tracked",
                    vec![(
                        "swell.host.PromiseRejectionTracked",
                        vec![
                            ("agent_id", values::text(agent_id)),
                            ("operation", operation),
                        ],
                    )],
                )
            }
            Issued::PromiseJob(realm) => {
                let realm_id = match realm {
                    None => None,
                    Some(realm) => Some(realm_id_of(scenario, agent_id, realm)?),
                };
                let job_id = scenario.identity(4);
                let mut payload = vec![
                    ("job_id", values::text(&job_id)),
                    ("agent_id", values::text(agent_id)),
                ];
                if let Some(realm_id) = realm_id {
                    input.insert("realm_id".to_owned(), values::text(&realm_id));
                    payload.push(("realm_id", values::text(&realm_id)));
                }
                Answer::took("enqueued", vec![("swell.host.PromiseJobEnqueued", payload)])
            }
        };
        Ok((answer, input))
    }
}

/// The identity of the realm of the agent `agent_id` that `realm`, a realm a hook was handed,
/// is: each realm the scenario holds of that agent is read as a `RealmRef` through
/// `Agent::with_cx` and compared. A realm the scenario does not hold is an adapter failure: the
/// engine hands a hook only realms of the agent.
fn realm_id_of(
    scenario: &mut Scenario,
    agent_id: &str,
    realm: RealmRef,
) -> Result<String, TargetError> {
    let reading = "reading the realm of `swell.host.HostEnqueuePromiseJob`";
    let Some(agent) = scenario.agents.get_mut(agent_id) else {
        return Err(TargetError::unavailable(reading, "the agent is not held"));
    };
    for (realm_id, held) in &scenario.realms {
        if held.agent != agent_id {
            continue;
        }
        let read = agent
            .with_cx(&held.value, |cx| cx.realm_ref(&held.value))
            .and_then(|read| read)
            .map_err(|error| unexpected(reading, error))?;
        if read == realm {
            return Ok(realm_id.clone());
        }
    }
    Err(TargetError::unavailable(
        reading,
        "the hook was handed a realm the scenario holds no identity for",
    ))
}

/// `CreateAgent`: `Agent::new` with the limits and the seeds of the input.
fn create_agent(scenario: &mut Scenario, input: &mut Input<'_>) -> Result<Answer, TargetError> {
    let limits = input.limits("limits")?;
    let hash_key = input.bytes("hash_key")?;
    let random_seed = input.bytes("random_seed")?;
    let seeds = values::seeds(&hash_key, &random_seed)?;
    let needed = limits.min_stack_bytes();
    if needed > STACK_BYTES {
        return Err(TargetError::unsupported(
            "`swell.host.CreateAgent` with these limits",
            format!(
                "the limits need a thread stack of {needed} bytes (Limits::min_stack_bytes, \
                 HOST-17) and the target runs on one of {STACK_BYTES}"
            ),
        ));
    }
    let agent = Agent::new(ConformanceHost::default(), limits, seeds).map_err(|error| {
        TargetError::unavailable("`swell.host.CreateAgent`", format!("{error:?}"))
    })?;
    let agent_id = scenario.identity(1);
    scenario.agents.insert(agent_id.clone(), agent);
    Ok(Answer::took(
        "created",
        vec![(
            "swell.host.AgentCreated",
            vec![("agent_id", values::text(&agent_id))],
        )],
    ))
}

/// `CreateRealm`: `Agent::create_realm` with no global setup and no [[HostDefined]].
fn create_realm(scenario: &mut Scenario, input: &mut Input<'_>) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let Some(agent) = scenario.agent(&agent_id) else {
        return Answer::not_held("no-agent");
    };
    let realm = match agent.create_realm(None, None) {
        Err(HostError::Faulted) => return Answer::faulted(&agent_id),
        Err(error) => return Err(unexpected("swell.host.CreateRealm", error)),
        Ok(Outcome::Normal(realm)) => realm,
        Ok(Outcome::Throw(_)) => {
            return Err(TargetError::unsupported(
                "`swell.host.CreateRealm` that throws",
                "create_realm answered Throw, and the model has no outcome for it (HOST-41)",
            ));
        }
        Ok(Outcome::Terminated(termination)) => {
            return Err(TargetError::unsupported(
                format!("`swell.host.CreateRealm` that ends in Terminated({termination:?})"),
                "the model has no outcome for a create_realm that ends this way (HOST-12, \
                 HOST-71)",
            ));
        }
    };
    let realm_id = scenario.identity(2);
    scenario.realms.insert(
        realm_id.clone(),
        Held {
            agent: agent_id.clone(),
            value: realm,
        },
    );
    Ok(Answer::took(
        "created",
        vec![(
            "swell.host.RealmCreated",
            vec![
                ("realm_id", values::text(&realm_id)),
                ("agent_id", values::text(&agent_id)),
            ],
        )],
    ))
}

/// `ParseScript`: `Agent::parse_script` of the source text, as UTF-8, in the realm the model
/// names, on the agent the model names.
fn parse_script(scenario: &mut Scenario, input: &mut Input<'_>) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let realm_id = input.text("realm_id")?;
    let source_text = input.text("source_text")?;
    if !scenario.agents.contains_key(&agent_id) {
        return Answer::not_held("no-agent");
    }
    let Some(realm) = scenario.realms.remove(&realm_id) else {
        return Answer::not_held("no-realm");
    };
    let parsed = match scenario.agent(&agent_id) {
        Some(agent) => parse_in(
            agent,
            &agent_id,
            (&realm_id, &realm),
            &source_text,
            Goal::Script,
            |agent, realm, source| agent.parse_script(realm, source, None),
        ),
        None => Answer::not_held("no-agent").map(Err),
    };
    scenario.realms.insert(realm_id.clone(), realm);
    let script = match parsed? {
        Ok(script) => script,
        Err(answer) => return Ok(answer),
    };
    let script_id = scenario.identity(3);
    scenario.scripts.insert(
        script_id.clone(),
        Held {
            agent: agent_id,
            value: script,
        },
    );
    Ok(Answer::took(
        "parsed",
        vec![(
            "swell.host.ScriptParsed",
            vec![
                ("script_id", values::text(&script_id)),
                ("realm_id", values::text(&realm_id)),
            ],
        )],
    ))
}

/// `ParseModule`: `Agent::parse_module` of the source text, as UTF-8, in the realm the model
/// names, on the agent the model names, with its `module_id` as its [[HostDefined]]
/// ([`ModuleName`]), which the model does not state (`UNMAPPED:` at `swell.host.ParseModule`)
/// and the load hook reads back from a request's referrer.
fn parse_module(scenario: &mut Scenario, input: &mut Input<'_>) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let realm_id = input.text("realm_id")?;
    let source_text = input.text("source_text")?;
    let named = scenario.next_identity(5);
    let Some(agent) = scenario.agents.get_mut(&agent_id) else {
        return Answer::not_held("no-agent");
    };
    let Some(realm) = scenario.realms.get(&realm_id) else {
        return Answer::not_held("no-realm");
    };
    let host_defined: HostDefined = Rc::new(ModuleName(named));
    let parsed = parse_in(
        agent,
        &agent_id,
        (&realm_id, realm),
        &source_text,
        Goal::Module,
        |agent, realm, source| agent.parse_module(realm, source, Some(host_defined)),
    )?;
    let module = match parsed {
        Ok(module) => module,
        Err(answer) => return Ok(answer),
    };
    let module_id = scenario.identity(5);
    scenario.modules.insert(
        module_id.clone(),
        Held {
            agent: agent_id,
            value: module,
        },
    );
    Ok(Answer::took(
        "parsed",
        vec![(
            "swell.host.ModuleParsed",
            vec![
                ("module_id", values::text(&module_id)),
                ("realm_id", values::text(&realm_id)),
            ],
        )],
    ))
}

/// What a module command does with the module it names: a call on its agent, or an answer
/// made without one.
enum Call<'s> {
    Made(&'s mut Agent<ConformanceHost>, &'s Module),
    Answered(Answer),
}

/// The agent `agent_id` and the module `module_id` of a module command, for its call.
///
/// A forced `faulted` is answered first, as the model's `before_row:` branch is, from the
/// agent's state (`Agent::state`, the one read a faulted agent answers); on an agent that is
/// alive, or one the scenario does not hold, the scenario's commands gave the engine no means
/// to reach it. Then a module the scenario does not hold is `no-module`, without a call. A
/// module it holds, named with a faulted agent, is `faulted` before whose module it is is read,
/// as the engine checks the agent first (HOST-48); the model states `faulted` only as forced,
/// and no scenario arranges a faulted agent with a module. A module it holds, named with an
/// alive agent it does not hold or with another agent than the one
/// that made it, is unsupported: `swell.host.Module` has no agent, so the model answers by the
/// module's state, and the interface answers `Err(ForeignHandle)` (HOST-153), which the model
/// has no outcome for, as for a script of another agent (HOST-45).
fn module_call<'s>(
    scenario: &'s mut Scenario,
    command: ModuleCommand,
    agent_id: &str,
    module_id: &str,
) -> Result<Call<'s>, TargetError> {
    let forced = scenario.take(Forced::ModuleFaulted(command));
    let agent = scenario.agents.get_mut(agent_id);
    if forced {
        return match agent {
            Some(agent) if agent.state() == AgentState::Faulted => {
                Answer::faulted(agent_id).map(Call::Answered)
            }
            _ => Err(TargetError::unsupported(
                format!("`{}` forced to `faulted`", command.name()),
                "the agent is not a faulted agent of the scenario: an agent faults only by a run \
                 that ends in Terminated(EngineFault) (HOST-71), and no command of the scenario \
                 ended so on it",
            )),
        };
    }
    let Some(held) = scenario.modules.get(module_id) else {
        return Answer::not_held("no-module").map(Call::Answered);
    };
    match agent {
        Some(agent) if agent.state() == AgentState::Faulted => {
            Answer::faulted(agent_id).map(Call::Answered)
        }
        Some(agent) if held.agent == agent_id => Ok(Call::Made(agent, &held.value)),
        _ => Err(foreign(
            command.name(),
            ("module", module_id),
            &held.agent,
            agent_id,
        )),
    }
}

/// A `value` (its kind and identity) the scenario holds as made by the agent `made_by`, named
/// in `command` with the agent `agent_id`, which the scenario does not hold or which did not
/// make it: unsupported, as the interface answers `Err(ForeignHandle)` (HOST-153).
fn foreign(command: &str, value: (&str, &str), made_by: &str, agent_id: &str) -> TargetError {
    let (kind, id) = value;
    TargetError::unsupported(
        format!(
            "`{command}` on the agent `{agent_id}` with the {kind} `{id}`, made by the agent `{made_by}`"
        ),
        format!(
            "the model's {kind} has no agent, so it answers by the {kind}'s state, and the \
             interface answers Err(ForeignHandle) for a handle of another agent (HOST-153), \
             which the model states no outcome for"
        ),
    )
}

/// `LoadRequestedModules`: `Agent::load_requested_modules` of the module with no hostDefined,
/// answered by the module's [[Status]] before and after the call (module documentation). The
/// hook calls the walk makes are recorded by the agent's host for the awaits of
/// `HostLoadImportedModule`.
fn load_requested_modules(
    scenario: &mut Scenario,
    input: &mut Input<'_>,
) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let module_id = input.text("module_id")?;
    let command = ModuleCommand::Load.name();
    let (agent, module) = match module_call(scenario, ModuleCommand::Load, &agent_id, &module_id)? {
        Call::Made(agent, module) => (agent, module),
        Call::Answered(answer) => return Ok(answer),
    };
    let before = match agent.module_status(module) {
        Err(HostError::Faulted) => return Answer::faulted(&agent_id),
        Err(error) => return Err(unexpected(command, error)),
        Ok(status) => status,
    };
    let promise = match agent.load_requested_modules(module, None) {
        Err(HostError::Faulted) => return Answer::faulted(&agent_id),
        Err(error) => return Err(unexpected(command, error)),
        Ok(Outcome::Normal(promise)) => promise,
        Ok(Outcome::Terminated(termination)) => {
            return Err(termination_unmapped(
                command,
                termination,
                "a load that a budget, the interrupt or a fault ends leaves the graph's modules \
                 new and its promise pending (HOST-76), and the model's outcomes of \
                 LoadRequestedModules state none of these ends",
            ));
        }
        Ok(Outcome::Throw(_)) => {
            return Err(TargetError::unavailable(
                format!("`{command}`"),
                "load_requested_modules answered Throw, which it never answers (HOST-39)",
            ));
        }
    };
    if before != ModuleStatus::New {
        return Ok(Answer::took("already-loaded", Vec::new()));
    }
    let after = agent
        .module_status(module)
        .map_err(|error| unexpected(command, error))?;
    match (after, agent.promise_state(&promise)) {
        (ModuleStatus::Unlinked, _) => Ok(Answer::took(
            "loaded",
            vec![status_changed(&module_id, "Unlinked")],
        )),
        (ModuleStatus::New, Ok(PromiseState::Pending)) => Ok(Answer::took("loading", Vec::new())),
        (ModuleStatus::New, Ok(PromiseState::Rejected(_))) => Err(TargetError::unsupported(
            format!("`{command}` whose graph's promise is rejected"),
            "the graph's promise is rejected, which leaves no request outstanding, so the \
             model's `loading` does not hold: by a request with an import attribute key the \
             host does not support (HOST-58; the model has no `UNMAPPED:` marker for it), or \
             by a load the host finished with an error before (HOST-61; `UNMAPPED:` at \
             `swell.host.LoadRequestedModules`, its result)",
        )),
        (after, promise) => Err(TargetError::unavailable(
            format!("`{command}`"),
            format!(
                "the module was New and is {after:?} after the call, its graph's promise \
                 {promise:?}"
            ),
        )),
    }
}

/// `text`, UTF-16 code units of the interface, as a `String` of the model; a lone surrogate,
/// which no `String` of the model holds (`swell.host.SourceText`, `UNMAPPED:`, HOST-35), is
/// unsupported.
fn utf16(what: &str, text: &[u16]) -> Result<String, TargetError> {
    String::from_utf16(text).map_err(|_| {
        TargetError::unsupported(
            format!("reading {what} of `swell.host.HostLoadImportedModule`"),
            "it holds a lone surrogate, which no String of the model holds (HOST-35)",
        )
    })
}

/// The answer to an await of `HostLoadImportedModule` on the agent `agent_id`: the oldest
/// request of a module referrer the agent's host recorded and no await answered, kept in the
/// scenario under a new `load_id`, as the branch, the event and the input the model states;
/// `None`, the runner's `NotIssued`, when the engine made no such call. It reads only what the
/// host recorded at the hook call and makes no call into the agent, so a request recorded
/// before the agent faulted is `requested` all the same; a request leaves the host's record
/// only with that answer.
fn awaited_load(scenario: &mut Scenario, agent_id: &str) -> Result<Option<Step>, TargetError> {
    let command = "swell.host.HostLoadImportedModule";
    let Some(agent) = scenario.agents.get_mut(agent_id) else {
        return Err(TargetError::unsupported(
            format!("awaiting `{command}` on the agent `{agent_id}`"),
            "the scenario holds no agent of this identity, so no engine issues the command on it",
        ));
    };
    let host = agent.host_mut();
    let Some(index) = host.next_load() else {
        return Ok(None);
    };
    let Some(recorded) = host.loads.get(index) else {
        return Ok(None);
    };
    let Some(referrer) = recorded.referrer.clone() else {
        return Err(TargetError::unavailable(
            format!("awaiting `{command}`"),
            "the hook was handed a referrer module the target did not parse, so the scenario \
             holds no identity for it",
        ));
    };
    let request = &recorded.request;
    let specifier = values::text(&utf16("the specifier", request.specifier())?);
    let mut attributes = Vec::new();
    for attribute in request.attributes() {
        let mut fields = BTreeMap::new();
        fields.insert(
            "key".to_owned(),
            values::text(&utf16("an attribute key", &attribute.key)?),
        );
        fields.insert(
            "value".to_owned(),
            values::text(&utf16("an attribute value", &attribute.value)?),
        );
        attributes.push(Node::Map(fields));
    }
    let attributes = Node::Seq(attributes);
    let request = host.loads.remove(index).request;
    let load_id = scenario.identity(6);
    scenario.loads.insert(
        load_id.clone(),
        Held {
            agent: agent_id.to_owned(),
            value: request,
        },
    );
    let mut input = BTreeMap::new();
    input.insert("agent_id".to_owned(), values::text(agent_id));
    input.insert("referrer".to_owned(), values::text(&referrer));
    input.insert("specifier".to_owned(), specifier.clone());
    input.insert("attributes".to_owned(), attributes.clone());
    let answer = Answer::took(
        "requested",
        vec![(
            "swell.host.ModuleLoadRequested",
            vec![
                ("load_id", values::text(&load_id)),
                ("agent_id", values::text(agent_id)),
                ("referrer", values::text(&referrer)),
                ("specifier", specifier),
                ("attributes", attributes),
            ],
        )],
    );
    Ok(Some((answer, input)))
}

/// `FinishLoadingImportedModule`: `Agent::finish_loading_imported_module` of the request kept
/// under `load_id`, with the module `module_id` (`finished`) or, with no module, a thrown
/// `TypeError` of a realm of the agent (`failed`; the error value is `UNMAPPED:`, HOST-61). No
/// walk of the loader runs below the call, so the graph goes on loading before it returns
/// (HOST-59). In the model's order, each without a call and the request kept: a load id the
/// scenario never held is `no-load`, an agent it does not hold `no-agent`, a faulted agent
/// `faulted`, for a held load and for one finished before (the model keeps it as a row); then,
/// on an alive agent, a load finished before (the interface took its request) is `no-load`,
/// which the model has no branch for. A load it
/// holds, finished on another agent than the one whose hook asked for it, is unsupported
/// (HOST-153): `swell.host.ModuleLoad` has no agent. A request the interface hands back stays
/// held.
fn finish_loading_imported_module(
    scenario: &mut Scenario,
    input: &mut Input<'_>,
    with_module: bool,
) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let load_id = input.text("load_id")?;
    let module_id = if with_module {
        Some(input.text("module_id")?)
    } else {
        None
    };
    let held = scenario.loads.get(&load_id);
    if held.is_none() && !scenario.finished.contains(&load_id) {
        return Answer::not_held("no-load");
    }
    let Some(agent) = scenario.agents.get_mut(&agent_id) else {
        return Answer::not_held("no-agent");
    };
    if agent.state() == AgentState::Faulted {
        return Answer::faulted(&agent_id);
    }
    let Some(load) = held else {
        return Answer::not_held("no-load");
    };
    if load.agent != agent_id {
        return Err(foreign(FINISH, ("load", &load_id), &load.agent, &agent_id));
    }
    let thrown;
    let result = match &module_id {
        Some(module_id) => match scenario.modules.get(module_id) {
            Some(held) if held.agent == agent_id => Ok(&held.value),
            _ => {
                return Err(TargetError::unsupported(
                    format!("`{FINISH}` with the module `{module_id}`"),
                    "the scenario holds no module of this identity made on this agent, and the \
                     interface finishes a load with a module value of the agent, which the model \
                     does not require (`UNMAPPED:` at `swell.host.FinishLoadingImportedModule`, \
                     HOST-31, HOST-153)",
                ));
            }
        },
        None => {
            let Some(realm) = scenario.realms.values().find(|held| held.agent == agent_id) else {
                return Err(TargetError::unavailable(
                    format!("`{FINISH}`"),
                    "the agent holds no realm to make the thrown value in",
                ));
            };
            thrown = thrown_error(agent, &realm.value)?;
            Err(&thrown)
        }
    };
    let Some(load) = scenario.loads.remove(&load_id) else {
        return Answer::not_held("no-load");
    };
    let (outcome, state) = match &module_id {
        Some(_) => ("finished", "Finished"),
        None => ("failed", "Failed"),
    };
    let ended = agent.finish_loading_imported_module(load.value, result);
    if ended.is_ok() {
        scenario.finished.insert(load_id.clone());
    }
    match ended {
        Ok(Outcome::Normal(())) => Ok(Answer::took(
            outcome,
            vec![(
                "swell.host.ModuleLoadEnded",
                vec![
                    ("load_id", values::text(&load_id)),
                    ("state", values::text(state)),
                ],
            )],
        )),
        Ok(Outcome::Terminated(termination)) => Err(termination_unmapped(
            FINISH,
            termination,
            "a finish whose graph's walk a budget, the interrupt or a fault ends leaves the \
             graph's modules new (HOST-76), and the model's outcomes of \
             FinishLoadingImportedModule state none of these ends",
        )),
        Ok(Outcome::Throw(_)) => Err(TargetError::unavailable(
            format!("`{FINISH}`"),
            "finish_loading_imported_module answered Throw, which it never answers",
        )),
        Err(FinishError { error, request }) => {
            scenario.loads.insert(
                load_id,
                Held {
                    agent: agent_id.clone(),
                    value: request,
                },
            );
            match error {
                FinishErrorKind::Faulted => Answer::faulted(&agent_id),
                FinishErrorKind::StaleHandle => Err(unexpected(FINISH, HostError::StaleHandle)),
                FinishErrorKind::ForeignHandle
                | FinishErrorKind::ModuleMismatch
                | FinishErrorKind::NotJsonModule => Err(TargetError::unsupported(
                    format!("`{FINISH}` that the interface hands back with {error:?}"),
                    "the model states no outcome for a finish the interface refuses: a module of \
                     another agent (HOST-153), a referrer that holds another module for the \
                     request (HOST-63), a request with `type: \"json\"` finished with a module \
                     that is not a JSON module (HOST-64)",
                )),
            }
        }
    }
}

/// A `TypeError` of `realm`, rooted, as the thrown value a failed load is finished with.
fn thrown_error(agent: &mut Agent<ConformanceHost>, realm: &Realm) -> Result<Root, TargetError> {
    let making = "making the thrown value of a failed `swell.host.FinishLoadingImportedModule`";
    agent
        .with_cx(realm, |cx| {
            let realm = cx.realm_ref(realm)?;
            match cx.new_error(realm, ErrorKind::TypeError, "the host failed this load")? {
                Ok(error) => cx.root(Value::Object(error)).map(Some),
                Err(_) => Ok(None),
            }
        })
        .and_then(|made| made)
        .map_err(|error| unexpected(making, error))?
        .ok_or_else(|| TargetError::unavailable(making, "making the TypeError ended abruptly"))
}

/// `EvaluateModule`: `Agent::evaluate_module` of the module, answered by its [[Status]] before
/// and after the call (module documentation): `Err(ModuleStatus { found: New | Unlinked })` is
/// `not-linked` with that status (HOST-43), and a module it leaves `EvaluatingAsync` is
/// `waiting`, kept for the await of `AsyncModuleExecutionSettled`. The promise the call answers
/// is not read: a body that throws rejects it and leaves the module `Evaluated` (HOST-38),
/// which the model's `evaluated` covers.
fn evaluate_module(scenario: &mut Scenario, input: &mut Input<'_>) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let module_id = input.text("module_id")?;
    let command = ModuleCommand::Evaluate.name();
    let (agent, module) =
        match module_call(scenario, ModuleCommand::Evaluate, &agent_id, &module_id)? {
            Call::Made(agent, module) => (agent, module),
            Call::Answered(answer) => return Ok(answer),
        };
    let before = match agent.module_status(module) {
        Err(HostError::Faulted) => return Answer::faulted(&agent_id),
        Err(error) => return Err(unexpected(command, error)),
        Ok(status) => status,
    };
    let after = match agent.evaluate_module(module) {
        Err(HostError::Faulted) => return Answer::faulted(&agent_id),
        Err(HostError::ModuleStatus {
            found: found @ (ModuleStatus::New | ModuleStatus::Unlinked),
        }) => {
            return Answer::refused(
                "not-linked",
                "swell.host.ModuleStatusConflict",
                vec![("status", values::text(status_name(found)))],
            );
        }
        Err(HostError::ModuleStatus { found }) => return Err(status_unmapped(command, found)),
        Err(HostError::ModuleTerminated) => {
            return Err(TargetError::unsupported(
                format!("`{command}` of a module whose graph a terminated evaluation cut"),
                "evaluate_module answers Err(ModuleTerminated) (HOST-74), and the model has no \
                 mark of a terminated module (`UNMAPPED:` at `swell.host.EvaluateModule`)",
            ));
        }
        Err(error) => return Err(unexpected(command, error)),
        Ok(Outcome::Normal(_promise)) => agent
            .module_status(module)
            .map_err(|error| unexpected(command, error))?,
        Ok(Outcome::Terminated(termination)) => {
            return Err(termination_unmapped(
                command,
                termination,
                "the modules that were evaluating stay so, marked terminated (`UNMAPPED:` at \
                 `swell.host.EvaluateModule`, HOST-70, HOST-74)",
            ));
        }
        Ok(Outcome::Throw(_)) => {
            return Err(TargetError::unavailable(
                format!("`{command}`"),
                "evaluate_module answered Throw, which it never answers (HOST-38)",
            ));
        }
    };
    match (before, after) {
        (ModuleStatus::EvaluatingAsync | ModuleStatus::Evaluated, _) => {
            Ok(Answer::took("already-evaluated", Vec::new()))
        }
        (ModuleStatus::Linked, ModuleStatus::EvaluatingAsync) => {
            scenario.settling.insert(module_id.clone());
            Ok(Answer::took(
                "waiting",
                vec![status_changed(&module_id, "EvaluatingAsync")],
            ))
        }
        (ModuleStatus::Linked, ModuleStatus::Evaluated) => Ok(Answer::took(
            "evaluated",
            vec![status_changed(&module_id, "Evaluated")],
        )),
        (before, after) => Err(TargetError::unavailable(
            format!("`{command}`"),
            format!(
                "evaluate_module answered Normal for a module that was {before:?} and is {after:?}"
            ),
        )),
    }
}

/// The goal a parse is made for: `ParseScript` or `ParseModule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    Script,
    Module,
}

impl Goal {
    fn command(self) -> &'static str {
        match self {
            Self::Script => "swell.host.ParseScript",
            Self::Module => "swell.host.ParseModule",
        }
    }
}

/// The parse of `source` on `agent` in `realm` by `parse`, the call of `goal`: the `Script` or
/// the `Module`, or the refusing branch it takes.
///
/// A realm of another agent is `ParseScript`'s `foreign-realm`, `Err(ForeignHandle)`
/// (HOST-45), after `faulted` as the engine checks the agent first (HOST-48). `ParseModule`
/// has no such branch (`UNMAPPED:` at `swell.host.ParseModule`, HOST-31), so there it is
/// unsupported.
///
/// A list of `SyntaxError`s is the model's `parse-failed` when each is an error of ECMA-262 or
/// the nesting limit (the `external:` of both commands names both). The parser also refuses a
/// construct a later slice brings, with a `SyntaxError` whose message says so
/// (`swell_syntax::MessageKind::Refusal`); the source is then a Script or a Module all the
/// same, so the refusal is `unsupported`, never `parse-failed`, as the test262 runner never
/// counts it as the `SyntaxError` a case asks for. The kind is read from each error's `message`
/// in `realm`.
fn parse_in<T>(
    agent: &mut Agent<ConformanceHost>,
    agent_id: &str,
    realm: (&str, &Held<Realm>),
    source: &str,
    goal: Goal,
    parse: impl FnOnce(&mut Agent<ConformanceHost>, &Realm, Source<'_>) -> Result<Parsed<T>, HostError>,
) -> Result<Result<T, Answer>, TargetError> {
    let (realm_id, held) = realm;
    let command = goal.command();
    let errors = match parse(agent, &held.value, Source::Utf8(source)) {
        Err(HostError::Faulted) => return Answer::faulted(agent_id).map(Err),
        Err(HostError::ForeignHandle) if goal == Goal::Script => {
            return Answer::refused("foreign-realm", "swell.host.ForeignHandle", Vec::new())
                .map(Err);
        }
        Err(HostError::ForeignHandle) => {
            return Err(TargetError::unsupported(
                format!(
                    "`{command}` on the agent `{agent_id}` in `{realm_id}`, made by the agent `{}`",
                    held.agent
                ),
                "the interface answers Err(ForeignHandle) for a realm of another agent, and the \
                 model states no outcome for it (`UNMAPPED:` at `swell.host.ParseModule`, \
                 HOST-31)",
            ));
        }
        Err(error) => {
            return Err(host_error(command, agent_id, realm, error));
        }
        Ok(Parsed::Parsed(parsed)) => return Ok(Ok(parsed)),
        Ok(Parsed::Terminated(Termination::MemoryBudget)) => {
            return Answer::refused(
                "memory-budget",
                "swell.host.Terminated",
                vec![("reason", values::text("MemoryBudget"))],
            )
            .map(Err);
        }
        Ok(Parsed::Terminated(termination)) => {
            return Err(TargetError::unsupported(
                format!("`{command}` that ends in Terminated({termination:?})"),
                format!(
                    "the model has no outcome for it: an engine fault while parsing is \
                     `UNMAPPED:` (HOST-71), and a parse ended by the interrupt flag at its start \
                     (HOST-166) has no outcome of `{command}`"
                ),
            ));
        }
        Ok(Parsed::Errors(errors)) => errors,
    };
    let messages = messages(agent, command, &held.value, &errors)?;
    let refusal = messages.iter().find(|message| {
        matches!(
            message_kind(without_position(message)),
            MessageKind::Refusal { .. }
        )
    });
    if let Some(refusal) = refusal {
        let kind = match goal {
            Goal::Script => "Script",
            Goal::Module => "Module",
        };
        return Err(TargetError::unsupported(
            format!("`{command}` of {source:?}"),
            format!(
                "the parser refuses a construct of a later slice: \"{refusal}\"; the source is \
                 a {kind} of ECMA-262, so this is not the model's parse-failed"
            ),
        ));
    }
    Answer::refused("parse-failed", "swell.host.ParseFailed", Vec::new()).map(Err)
}

/// The `message` of each error object in `errors` the parse of `command` answered, read in
/// `realm`.
fn messages(
    agent: &mut Agent<ConformanceHost>,
    command: &str,
    realm: &Realm,
    errors: &[Root],
) -> Result<Vec<String>, TargetError> {
    let reading = format!("reading the SyntaxErrors of `{command}`");
    agent
        .with_cx(realm, |cx| {
            errors
                .iter()
                .map(|error| message(cx, error))
                .collect::<Option<Vec<String>>>()
        })
        .map_err(|error| unexpected(&reading, error))?
        .ok_or_else(|| TargetError::unavailable(reading, "an error has no String `message`"))
}

/// The `message` of the error object `error` holds, when it is a String.
fn message(cx: &mut Cx<'_, ConformanceHost>, error: &Root) -> Option<String> {
    let Value::Object(object) = cx.get(error).ok()? else {
        return None;
    };
    let key = PropertyKey::String(cx.new_string("message").ok()?);
    let Value::String(text) = cx.get_property(object, key).ok()?.ok()? else {
        return None;
    };
    cx.to_rust_string_lossy(text).ok()
}

/// `text` without the ` (<line>:<column>)` the engine adds to a parse error's message.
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

/// `Collect`: `Agent::collect`. A forced `engine-fault` sets the fault switch at `collect`
/// first (`Agent::inject_fault`, HOST-71).
fn collect(scenario: &mut Scenario, input: &mut Input<'_>) -> Result<Answer, TargetError> {
    let agent_id = input.text("agent_id")?;
    let fault = scenario.take(Forced::CollectFault);
    let Some(agent) = scenario.agent(&agent_id) else {
        return Answer::not_held("no-agent");
    };
    if fault {
        agent.inject_fault(FaultPoint::Collect);
    }
    match agent.collect() {
        Err(HostError::Faulted) => Answer::faulted(&agent_id),
        Err(error) => Err(unexpected("swell.host.Collect", error)),
        Ok(Outcome::Normal(_)) => Ok(Answer::took("collected", Vec::new())),
        Ok(Outcome::Terminated(Termination::EngineFault)) => {
            Ok(Answer::terminated(&agent_id, Termination::EngineFault))
        }
        Ok(other) => Err(TargetError::unavailable(
            "`swell.host.Collect`",
            format!("collect answered {other:?}, which decision 18 rules out"),
        )),
    }
}

/// The event `name` with `payload`, as observed in the scenario `correlation` at `sequence`.
fn observed(
    name: &str,
    payload: Vec<(&'static str, Node)>,
    correlation: &CorrelationId,
    sequence: u64,
) -> Result<ObservedEvent, TargetError> {
    let mut event = ObservedEvent::new(named::<EventRef>(name)?);
    for (field, node) in payload {
        event = event.with(field, node);
    }
    Ok(event.in_activity(correlation.clone()).at(sequence))
}

/// `answer` of `command` as the runner's result, its events published in the scenario
/// `correlation`, after every event the scenario published before.
fn published(
    scenario: &mut Scenario,
    command: &str,
    answer: Answer,
    correlation: &CorrelationId,
) -> Result<SemanticCommandResult, TargetError> {
    let outcome = OutcomeName::new(answer.outcome).map_err(|error| {
        TargetError::unavailable(format!("naming `{}`", answer.outcome), error.to_string())
    })?;
    let mut result =
        SemanticCommandResult::took(OutcomeRef::new(named::<CommandRef>(command)?, outcome));
    result.error = answer.error;
    for (name, payload) in answer.events {
        let sequence = u64::try_from(scenario.published.len()).unwrap_or(u64::MAX);
        let event = observed(name, payload, correlation, sequence)?;
        scenario.published.push(event.clone());
        result = result.emitting(event);
    }
    Ok(result)
}

/// The agent an await names: its `agent_id` input where the runner states one, else the
/// awaited instance.
fn awaited_agent(request: &AwaitRequest) -> Option<String> {
    match request
        .compared
        .get("agent_id")
        .unwrap_or(&request.instance)
    {
        Node::Text(agent_id) => Some(agent_id.clone()),
        _ => None,
    }
}

impl ConformanceTarget for SwellTarget {
    fn identity(&self) -> Result<ImplementationIdentity, TargetError> {
        Ok(self.identity.clone())
    }

    fn begin_scenario(&self, _scenario: &ScenarioContext) -> Result<(), TargetError> {
        *self.scenario.borrow_mut() = Some(Scenario::default());
        Ok(())
    }

    fn end_scenario(&self, _scenario: &ScenarioContext) -> Result<(), TargetError> {
        *self.scenario.borrow_mut() = None;
        Ok(())
    }

    fn execute_command(
        &self,
        request: SemanticCommandRequest,
    ) -> Result<SemanticCommandResult, TargetError> {
        self.with(|scenario| {
            let command = request.command.to_string();
            let answer = self.issue(scenario, &command, &request.input)?;
            published(scenario, &command, answer, &request.correlation)
        })
    }

    fn query_view(&self, request: SemanticViewRequest) -> Result<SemanticViewResult, TargetError> {
        Err(TargetError::unsupported(
            format!("reading `{}`", request.view),
            "the model of the host interface declares no view",
        ))
    }

    fn observe_events(
        &self,
        request: EventObservationRequest,
    ) -> Result<Vec<ObservedEvent>, TargetError> {
        self.with(|scenario| {
            Ok(scenario
                .published
                .iter()
                .filter(|event| event.event == request.event)
                .cloned()
                .collect())
        })
    }

    /// Accepts a forced outcome the call reaches for real, arranges `Collect`'s `engine-fault`
    /// and keeps a forced outcome of `PerformMicrotaskCheckpoint` for the check of its call;
    /// every other one is unsupported (module documentation).
    fn configure_external_outcome(
        &self,
        request: ExternalOutcomeControl,
    ) -> Result<(), TargetError> {
        let command = request.force.command.to_string();
        let outcome = request.force.outcome.to_string();
        let module = ModuleCommand::of(&command);
        let forced = match (command.as_str(), outcome.as_str(), module) {
            (
                "swell.host.EvaluateScript",
                "interrupted" | "step-budget" | "memory-budget" | "threw",
                _,
            )
            | ("swell.host.ParseScript" | "swell.host.ParseModule", "parse-failed", _)
            | ("swell.host.LoadRequestedModules", "loaded", _)
            | ("swell.host.LinkModule", "threw" | "memory-budget", _)
            | ("swell.host.EvaluateModule", "waiting", _) => return Ok(()),
            (_, "faulted", Some(module)) => Forced::ModuleFaulted(module),
            ("swell.host.Collect", "engine-fault", _) => Forced::CollectFault,
            ("swell.host.PerformMicrotaskCheckpoint", "step-budget" | "memory-budget", _) => {
                Forced::CheckpointBudget
            }
            ("swell.host.PerformMicrotaskCheckpoint", "interrupted", _) => {
                Forced::CheckpointInterrupt
            }
            _ => {
                let why = if let Some(slice) = later_slice(&command) {
                    format!("the engine has no entry point for `{command}`; {slice} brings it")
                } else if outcome == "engine-fault"
                    && matches!(
                        command.as_str(),
                        "swell.host.EvaluateScript" | "swell.host.PerformMicrotaskCheckpoint"
                    )
                {
                    "the fault switch of the interface has no point at evaluate_script or \
                     perform_microtask_checkpoint (FaultPoint: ParseScript, CreateRealm, \
                     Collect; HOST-71)"
                        .to_owned()
                } else if matches!(
                    command.as_str(),
                    "swell.host.ParseScript" | "swell.host.ParseModule"
                ) && outcome == "memory-budget"
                {
                    "a parse passes the memory budget only with limits and a source that reach \
                     it, and the target runs the scenario's own; the model states this answer \
                     only as forced, with no requirement of its own"
                        .to_owned()
                } else {
                    format!("the target has no means to reach `{outcome}` of `{command}`")
                };
                return Err(TargetError::unsupported(
                    format!("forcing `{}`", request.force),
                    why,
                ));
            }
        };
        self.with(|scenario| {
            scenario.forced = Some(forced);
            Ok(())
        })
    }

    fn redeliver_event(&self, request: RedeliveryRequest) -> Result<(), TargetError> {
        Err(TargetError::unsupported(
            format!("delivering `{}` again", request.event),
            "the model of the host interface declares no binding",
        ))
    }

    /// Answers an await of `HostEnqueuePromiseJob`, `HostPromiseRejectionTracker` or
    /// `HostLoadImportedModule` from the calls the agent's host recorded, in their order, and
    /// one of `AsyncModuleExecutionSettled` from the module's [[Status]] after a checkpoint;
    /// every other await is unsupported (module documentation).
    fn await_outcome(&self, request: AwaitRequest) -> Result<AwaitAnswer, TargetError> {
        let command = request.command.to_string();
        let reached =
            |scenario: &mut Scenario, answered: Option<Step>| -> Result<AwaitAnswer, TargetError> {
                let Some((answer, input)) = answered else {
                    return Ok(AwaitAnswer::NotIssued { elapsed_ms: None });
                };
                let result = published(scenario, &command, answer, &request.correlation)?;
                Ok(AwaitAnswer::Reached {
                    result,
                    input,
                    elapsed_ms: None,
                })
            };
        if command == "swell.host.AsyncModuleExecutionSettled" {
            let module = request
                .compared
                .get("module_id")
                .unwrap_or(&request.instance);
            let Node::Text(module_id) = module else {
                return Err(TargetError::unavailable(
                    format!("awaiting `{command}`"),
                    "the await names no module by its identity",
                ));
            };
            return self.with(|scenario| {
                let answered = self.awaited_settle(scenario, module_id)?;
                reached(scenario, answered)
            });
        }
        if command == "swell.host.HostLoadImportedModule" {
            let Some(agent_id) = awaited_agent(&request) else {
                return Err(TargetError::unavailable(
                    format!("awaiting `{command}`"),
                    "the await names no agent by its identity",
                ));
            };
            return self.with(|scenario| {
                let answered = awaited_load(scenario, &agent_id)?;
                reached(scenario, answered)
            });
        }
        let Some(hook) = recorded_hook(&command) else {
            return Err(TargetError::unsupported(
                format!("awaiting `{command}` on an instance"),
                match later_slice(&command) {
                    Some(slice) => format!("the engine never issues `{command}` yet; {slice}"),
                    None => format!("the model has no command `{command}` the engine issues"),
                },
            ));
        };
        let Some(agent_id) = awaited_agent(&request) else {
            return Err(TargetError::unavailable(
                format!("awaiting `{command}`"),
                "the await names no agent by its identity",
            ));
        };
        self.with(|scenario| {
            let (answer, input) = Self::awaited(scenario, &command, hook, &agent_id)?;
            let result = published(scenario, &command, answer, &request.correlation)?;
            Ok(AwaitAnswer::Reached {
                result,
                input,
                elapsed_ms: None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ess_primitives::facts::Number;
    use ess_primitives::node::Node;

    use ess_conformance::target::{ImplementationIdentity, TargetError};
    use swell::{Agent, CheckpointReport, HostError, InterruptHandle, Outcome};

    use super::{
        Answer, ConformanceHost, Forced, Hook, Interrupter, ModuleCommand, Referrer, STACK_BYTES,
        Scenario, SwellTarget, awaited_load, create_agent, create_realm, parse_script,
        sets_the_flag, values,
    };
    use crate::values::Input;
    use swell::{FaultPoint, ModuleStatus};

    fn limits() -> Node {
        let mut fields = BTreeMap::new();
        for (name, value) in [
            ("steps_per_entry", 1_000_000_i64),
            ("memory_bytes", 67_108_864),
            ("frame_depth", 10_000),
            ("reentry_depth", 256),
            ("parser_nesting", 1_000),
            ("string_length", 1_073_741_824),
            ("bigint_bits", 1_048_576),
        ] {
            fields.insert(name.to_owned(), Node::Number(Number::from(value)));
        }
        Node::Map(fields)
    }

    fn create_agent_input(limits: Node) -> BTreeMap<String, Node> {
        let mut input = BTreeMap::new();
        input.insert("limits".to_owned(), limits);
        input.insert("hash_key".to_owned(), values::text("Zw=="));
        input.insert("random_seed".to_owned(), values::text("Zw=="));
        input
    }

    fn created(answer: &Answer) -> bool {
        answer.outcome == "created" && answer.error.is_none() && answer.events.len() == 1
    }

    /// The limits a `CreateAgent` input of the suite gives are read as exactly these limits, and
    /// the stack they need by `Limits::min_stack_bytes()` fits [`STACK_BYTES`]. The need is the
    /// engine's own answer, not a number held here, so a measured change of its constants does
    /// not break this test; a need beyond the thread does.
    #[test]
    fn the_suites_limits_fit_the_targets_stack() {
        let fields = create_agent_input(limits());
        let mut input = Input::new("swell.host.CreateAgent", &fields);
        let read = input.limits("limits").map_err(|error| error.to_string());
        let suite = swell::Limits {
            steps_per_entry: 1_000_000,
            memory_bytes: 67_108_864,
            frame_depth: 10_000,
            reentry_depth: 256,
            parser_nesting: 1_000,
            string_length: 1_073_741_824,
            bigint_bits: 1_048_576,
        };
        assert_eq!(read, Ok(suite));
        let needed = suite.min_stack_bytes();
        assert!(needed <= STACK_BYTES, "{needed} > {STACK_BYTES}");
    }

    #[test]
    fn an_agent_is_created_and_named_by_a_new_identity() {
        let mut scenario = Scenario::default();
        let fields = create_agent_input(limits());
        let mut input = Input::new("swell.host.CreateAgent", &fields);
        let answer = create_agent(&mut scenario, &mut input);
        assert!(answer.is_ok_and(|answer| created(&answer)));
        assert!(input.finish().is_ok());
        assert_eq!(
            scenario.agents.keys().collect::<Vec<_>>(),
            ["00000001-0000-4000-8000-000000000001"]
        );
    }

    const AGENT: &str = "00000001-0000-4000-8000-000000000001";
    const REALM: &str = "00000002-0000-4000-8000-000000000002";

    fn fields(pairs: &[(&str, &str)]) -> BTreeMap<String, Node> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), values::text(value)))
            .collect()
    }

    /// A scenario with the agent `AGENT` and its realm `REALM`.
    fn agent_and_realm() -> Scenario {
        let mut scenario = Scenario::default();
        let input = create_agent_input(limits());
        let answer = create_agent(&mut scenario, &mut Input::new("CreateAgent", &input));
        assert!(answer.is_ok_and(|answer| created(&answer)));
        let input = fields(&[("agent_id", AGENT)]);
        let answer = create_realm(&mut scenario, &mut Input::new("CreateRealm", &input));
        assert!(answer.is_ok_and(|answer| created(&answer)));
        scenario
    }

    /// The branch and the error `ParseScript` of `source` answers on `AGENT` in `REALM`.
    fn parse(
        scenario: &mut Scenario,
        source: &str,
    ) -> Result<(&'static str, Option<String>), TargetError> {
        let input = fields(&[
            ("agent_id", AGENT),
            ("realm_id", REALM),
            ("source_text", source),
        ]);
        parse_script(scenario, &mut Input::new("ParseScript", &input)).map(|answer| {
            (
                answer.outcome,
                answer.error.map(|error| error.error.to_string()),
            )
        })
    }

    #[test]
    fn a_construct_the_parser_refuses_until_a_later_slice_is_unsupported_not_parse_failed() {
        let mut scenario = agent_and_realm();
        let answer = parse(&mut scenario, "if (a) function f() {}");
        assert!(
            answer.as_ref().is_err_and(|error| error.is_unsupported()
                && error.to_string().contains(
                    "function declaration as an if clause is not supported before slice 18"
                )),
            "{answer:?}"
        );
    }

    #[test]
    fn a_grammar_error_is_parse_failed() {
        let mut scenario = agent_and_realm();
        let answer = parse(&mut scenario, ")").map_err(|error| error.to_string());
        assert_eq!(
            answer,
            Ok(("parse-failed", Some("swell.host.ParseFailed".to_owned())))
        );
    }

    #[test]
    fn a_realm_of_another_agent_is_foreign_realm() {
        let mut scenario = agent_and_realm();
        let input = create_agent_input(limits());
        let answer = create_agent(&mut scenario, &mut Input::new("CreateAgent", &input));
        assert!(answer.is_ok_and(|answer| created(&answer)));
        let other = "00000001-0000-4000-8000-000000000003";
        let input = fields(&[
            ("agent_id", other),
            ("realm_id", REALM),
            ("source_text", "1 + 1;"),
        ]);
        let answer = parse_script(&mut scenario, &mut Input::new("ParseScript", &input))
            .map(|answer| {
                (
                    answer.outcome,
                    answer.error.map(|error| error.error.to_string()),
                )
            })
            .map_err(|error| error.to_string());
        assert_eq!(
            answer,
            Ok(("foreign-realm", Some("swell.host.ForeignHandle".to_owned())))
        );
    }

    /// The branches of `Interrupt` on `AGENT` and then of two runs of `1 + 1;`, over a target
    /// that sets the interrupt flag with `interrupter`.
    fn interrupt_then_run_twice(interrupter: Interrupter) -> Result<[&'static str; 3], String> {
        let mut scenario = agent_and_realm();
        assert_eq!(
            parse(&mut scenario, "1 + 1;").map_err(|error| error.to_string()),
            Ok(("parsed", None))
        );
        let target = SwellTarget::new(ImplementationIdentity::new("swell", "test"), interrupter);
        let agent = fields(&[("agent_id", AGENT)]);
        let run = fields(&[
            ("agent_id", AGENT),
            ("script_id", "00000003-0000-4000-8000-000000000003"),
        ]);
        let evaluate = |scenario: &mut Scenario| {
            target
                .evaluate_script(scenario, &mut Input::new("EvaluateScript", &run))
                .map(|answer| answer.outcome)
                .map_err(|error| error.to_string())
        };
        let set = target
            .interrupt(&mut scenario, &mut Input::new("Interrupt", &agent))
            .map(|answer| answer.outcome)
            .map_err(|error| error.to_string())?;
        let first = evaluate(&mut scenario)?;
        let second = evaluate(&mut scenario)?;
        Ok([set, first, second])
    }

    #[test]
    fn an_interrupt_ends_the_next_run_and_is_cleared_by_it() {
        assert_eq!(
            interrupt_then_run_twice(sets_the_flag),
            Ok(["set", "interrupted", "completed"])
        );
        fn leaves_the_flag_unset(_handle: &InterruptHandle) {}
        assert_eq!(
            interrupt_then_run_twice(leaves_the_flag_unset),
            Ok(["set", "completed", "completed"])
        );
    }

    #[test]
    fn a_limit_outside_its_rust_type_is_unsupported() {
        let Node::Map(mut fields) = limits() else {
            unreachable!()
        };
        fields.insert(
            "frame_depth".to_owned(),
            Node::Number(Number::from(1_i64 << 40)),
        );
        let input_fields = create_agent_input(Node::Map(fields));
        let mut input = Input::new("swell.host.CreateAgent", &input_fields);
        let answer = create_agent(&mut Scenario::default(), &mut input);
        assert!(answer.is_err_and(|error| error.is_unsupported()));
    }

    #[test]
    fn a_forced_outcome_is_taken_by_its_own_command_once() {
        let mut scenario = Scenario {
            forced: Some(Forced::CollectFault),
            ..Scenario::default()
        };
        assert!(scenario.take(Forced::CollectFault));
        assert!(!scenario.take(Forced::CollectFault));
        assert_eq!(scenario.take_checkpoint(), None);
        scenario.forced = Some(Forced::CheckpointInterrupt);
        assert!(!scenario.take(Forced::CollectFault));
        assert_eq!(
            scenario.take_checkpoint(),
            Some(Forced::CheckpointInterrupt)
        );
        assert_eq!(scenario.take_checkpoint(), None);
    }

    fn target() -> SwellTarget {
        SwellTarget::new(ImplementationIdentity::new("swell", "test"), sets_the_flag)
    }

    /// The branch `EvaluateScript` of `source`, parsed on `AGENT` in `REALM`, answers.
    fn run(scenario: &mut Scenario, source: &str) -> Result<&'static str, String> {
        let parsed = parse(scenario, source).map_err(|error| error.to_string())?;
        assert_eq!(parsed, ("parsed", None));
        let script_id = format!("00000003-0000-4000-8000-{:012x}", scenario.made);
        let input = fields(&[("agent_id", AGENT), ("script_id", &script_id)]);
        target()
            .evaluate_script(scenario, &mut Input::new("EvaluateScript", &input))
            .map(|answer| answer.outcome)
            .map_err(|error| error.to_string())
    }

    /// The branch `PerformMicrotaskCheckpoint` on `AGENT` answers over `target`.
    fn checkpoint(target: &SwellTarget, scenario: &mut Scenario) -> Result<&'static str, String> {
        let input = fields(&[("agent_id", AGENT)]);
        target
            .perform_microtask_checkpoint(scenario, &mut Input::new("Checkpoint", &input))
            .map(|answer| answer.outcome)
            .map_err(|error| error.to_string())
    }

    fn pending(scenario: &mut Scenario) -> Option<usize> {
        scenario.agent(AGENT)?.pending_microtasks().ok()
    }

    /// HOST-79 through the target: the job a script queued stays queued until the checkpoint,
    /// which runs it and answers `drained` with the queue empty; a checkpoint that runs no job
    /// answers `drained` too, with the job still queued, which only a later read can tell.
    #[test]
    fn the_checkpoint_runs_the_queued_job_and_answers_drained() {
        let mut scenario = agent_and_realm();
        let source = "var ran = false; Promise.resolve().then(function () { ran = true; });";
        assert_eq!(run(&mut scenario, source), Ok("completed"));
        assert_eq!(pending(&mut scenario), Some(1));
        assert_eq!(checkpoint(&target(), &mut scenario), Ok("drained"));
        assert_eq!(pending(&mut scenario), Some(0));
        assert_eq!(
            run(&mut scenario, "if (!ran) { throw 0; }"),
            Ok("completed")
        );

        fn runs_no_job(
            _agent: &mut Agent<ConformanceHost>,
        ) -> Result<Outcome<CheckpointReport>, HostError> {
            Ok(Outcome::Normal(CheckpointReport {
                promise_jobs: 0,
                host_microtasks: 0,
            }))
        }
        let mut scenario = agent_and_realm();
        assert_eq!(run(&mut scenario, source), Ok("completed"));
        let planted = target().with_checkpoint(runs_no_job);
        assert_eq!(checkpoint(&planted, &mut scenario), Ok("drained"));
        assert_eq!(pending(&mut scenario), Some(1));
        assert_eq!(run(&mut scenario, "if (!ran) { throw 0; }"), Ok("threw"));
    }

    /// A forced budget on an empty queue and a forced `interrupted` with no `Interrupt` have no
    /// means to be reached; with the `Interrupt` the checkpoint reaches `interrupted` for real.
    #[test]
    fn a_forced_checkpoint_outcome_needs_the_means_to_reach_it() {
        let mut scenario = agent_and_realm();
        scenario.forced = Some(Forced::CheckpointBudget);
        let answer = checkpoint(&target(), &mut scenario);
        assert!(
            answer
                .as_ref()
                .is_err_and(|error| error.contains("empty queue")),
            "{answer:?}"
        );
        scenario.forced = Some(Forced::CheckpointInterrupt);
        let answer = checkpoint(&target(), &mut scenario);
        assert!(
            answer
                .as_ref()
                .is_err_and(|error| error.contains("Interrupt")),
            "{answer:?}"
        );
        let agent = fields(&[("agent_id", AGENT)]);
        let set = target()
            .interrupt(&mut scenario, &mut Input::new("Interrupt", &agent))
            .map(|answer| answer.outcome)
            .map_err(|error| error.to_string());
        assert_eq!(set, Ok("set"));
        scenario.forced = Some(Forced::CheckpointInterrupt);
        assert_eq!(checkpoint(&target(), &mut scenario), Ok("interrupted"));
        assert_eq!(checkpoint(&target(), &mut scenario), Ok("drained"));
    }

    /// The branch, the input and the event payload an await of `hook` on `AGENT` answers.
    type Awaited = (
        &'static str,
        BTreeMap<String, Node>,
        Vec<(&'static str, Node)>,
    );

    fn awaited(scenario: &mut Scenario, command: &str, hook: Hook) -> Result<Awaited, String> {
        SwellTarget::awaited(scenario, command, hook, AGENT)
            .map(|(mut answer, input)| {
                let payload = answer
                    .events
                    .pop()
                    .map(|(_, payload)| payload)
                    .unwrap_or_default();
                (answer.outcome, input, payload)
            })
            .map_err(|error| error.to_string())
    }

    /// HOST-121 and HOST-83 through the target: each hook call is answered once, in the order the
    /// engine made it, with its operation or the identity of its realm; one more await of a hook
    /// the engine did not call again is unsupported.
    #[test]
    fn an_await_answers_the_hook_calls_in_their_order() {
        let mut scenario = agent_and_realm();
        assert_eq!(
            run(&mut scenario, "var p = Promise.reject(1);"),
            Ok("completed")
        );
        assert_eq!(
            run(&mut scenario, "p.catch(function () {});"),
            Ok("completed")
        );
        let tracker = "swell.host.HostPromiseRejectionTracker";
        let mut operations = Vec::new();
        for _ in 0..2 {
            let (outcome, input, payload) =
                awaited(&mut scenario, tracker, Hook::RejectionTracker).unwrap_or_default();
            assert_eq!(outcome, "tracked");
            assert_eq!(input.get("agent_id"), Some(&values::text(AGENT)));
            assert_eq!(payload.len(), 2);
            operations.push(input.get("operation").cloned());
        }
        assert_eq!(
            operations,
            [Some(values::text("reject")), Some(values::text("handle"))]
        );
        let again = awaited(&mut scenario, tracker, Hook::RejectionTracker);
        assert!(
            again
                .as_ref()
                .is_err_and(|error| error.contains("made no call")),
            "{again:?}"
        );

        let job = "swell.host.HostEnqueuePromiseJob";
        let (outcome, input, payload) =
            awaited(&mut scenario, job, Hook::PromiseJob).unwrap_or_default();
        assert_eq!(outcome, "enqueued");
        assert_eq!(input.get("realm_id"), Some(&values::text(REALM)));
        assert_eq!(
            payload.iter().map(|(field, _)| *field).collect::<Vec<_>>(),
            ["job_id", "agent_id", "realm_id"]
        );
        assert!(awaited(&mut scenario, job, Hook::PromiseJob).is_err());
    }

    /// An answer as one line: its branch, its error with the `status` it carries, and each
    /// event with the `status` or `state` its payload carries.
    fn line(answer: &Answer) -> String {
        let mut text = answer.outcome.to_owned();
        if let Some(error) = &answer.error {
            text.push_str(&format!(" {}", error.error));
            if let Some(Node::Text(status)) = error.fields.get("status") {
                text.push_str(&format!("({status})"));
            }
        }
        for (event, payload) in &answer.events {
            text.push_str(&format!(" {}", event.trim_start_matches("swell.host.")));
            for (field, value) in payload {
                if let ("status" | "state", Node::Text(value)) = (*field, value) {
                    text.push_str(&format!("({value})"));
                }
            }
        }
        text
    }

    /// The line `swell.host.<command>` with `input` answers over `target`.
    fn issue(
        target: &SwellTarget,
        scenario: &mut Scenario,
        command: &str,
        input: &[(&str, &str)],
    ) -> Result<String, String> {
        target
            .issue(scenario, &format!("swell.host.{command}"), &fields(input))
            .map(|answer| line(&answer))
            .map_err(|error| error.to_string())
    }

    /// The identity of the module `ParseModule` of `source` on `AGENT` in `REALM` made.
    fn module(scenario: &mut Scenario, source: &str) -> String {
        let input = fields(&[
            ("agent_id", AGENT),
            ("realm_id", REALM),
            ("source_text", source),
        ]);
        let answer = target()
            .issue(scenario, "swell.host.ParseModule", &input)
            .expect("the module parses");
        assert_eq!(line(&answer), "parsed ModuleParsed");
        match answer
            .events
            .first()
            .and_then(|(_, payload)| payload.first())
        {
            Some(("module_id", Node::Text(module_id))) => module_id.clone(),
            other => panic!("ModuleParsed carries no module_id first: {other:?}"),
        }
    }

    /// The [[Status]] of the module `module_id` of `AGENT`, read through the interface.
    fn status(scenario: &mut Scenario, module_id: &str) -> Option<ModuleStatus> {
        let held = scenario.modules.get(module_id)?;
        scenario
            .agents
            .get(&held.agent)?
            .module_status(&held.value)
            .ok()
    }

    /// HOST-42, HOST-43 and the model's branches by status through the target: each command
    /// answers by the status before and after its call, and `not-linked` carries the status.
    #[test]
    fn a_module_goes_through_its_statuses_by_the_module_commands() {
        let target = target();
        let mut scenario = agent_and_realm();
        let module_id = module(&mut scenario, "export default 1;");
        let module = [("agent_id", AGENT), ("module_id", module_id.as_str())];
        let mut run = |command: &str| issue(&target, &mut scenario, command, &module);
        let not_linked = "not-linked swell.host.ModuleStatusConflict";
        assert_eq!(run("EvaluateModule"), Ok(format!("{not_linked}(New)")));
        let link_new = run("LinkModule");
        assert!(
            link_new
                .as_ref()
                .is_err_and(|error| error.contains("HOST-42")),
            "{link_new:?}"
        );
        assert_eq!(
            run("LoadRequestedModules").as_deref(),
            Ok("loaded ModuleStatusChanged(Unlinked)")
        );
        assert_eq!(run("EvaluateModule"), Ok(format!("{not_linked}(Unlinked)")));
        assert_eq!(run("LoadRequestedModules").as_deref(), Ok("already-loaded"));
        assert_eq!(
            run("LinkModule").as_deref(),
            Ok("linked ModuleStatusChanged(Linked)")
        );
        assert_eq!(run("LinkModule").as_deref(), Ok("already-linked"));
        assert_eq!(
            run("EvaluateModule").as_deref(),
            Ok("evaluated ModuleStatusChanged(Evaluated)")
        );
        assert_eq!(run("EvaluateModule").as_deref(), Ok("already-evaluated"));
        assert_eq!(run("LinkModule").as_deref(), Ok("already-linked"));
        assert_eq!(run("LoadRequestedModules").as_deref(), Ok("already-loaded"));
        assert_eq!(
            status(&mut scenario, &module_id),
            Some(ModuleStatus::Evaluated)
        );
    }

    /// The load hook through the target: each request is awaited once, in the order of the
    /// hook calls, with its referrer's identity, and finished once; a finish with no walk below
    /// continues the graph before it returns (HOST-59), so the importer is `Unlinked` after the
    /// last finish; a failed finish rejects the graph and leaves it `New`.
    #[test]
    fn a_load_the_hook_asked_for_is_awaited_then_finished_once() {
        let target = target();
        let mut scenario = agent_and_realm();
        // A module held before the importer, so that the referrer is the importer's own
        // identity and not the agent's first module.
        module(&mut scenario, "export default 0;");
        let importer = module(&mut scenario, "import './a.mjs'; import './b.mjs';");
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        let mut loads = Vec::new();
        for specifier in ["./a.mjs", "./b.mjs"] {
            let (answer, input) = awaited_load(&mut scenario, AGENT)
                .expect("the await answers")
                .expect("the hook was called");
            assert_eq!(line(&answer), "requested ModuleLoadRequested");
            assert_eq!(input.get("referrer"), Some(&values::text(&importer)));
            assert_eq!(input.get("specifier"), Some(&values::text(specifier)));
            assert_eq!(input.get("attributes"), Some(&Node::Seq(Vec::new())));
            match answer
                .events
                .first()
                .and_then(|(_, payload)| payload.first())
            {
                Some(("load_id", Node::Text(load_id))) => loads.push(load_id.clone()),
                other => panic!("ModuleLoadRequested carries no load_id first: {other:?}"),
            }
        }
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
        let [first, second] = loads.as_slice() else {
            panic!("two loads: {loads:?}");
        };
        let dependency = module(&mut scenario, "export default 1;");
        let finish = [
            ("agent_id", AGENT),
            ("load_id", first.as_str()),
            ("module_id", dependency.as_str()),
        ];
        let finish_a = "FinishLoadingImportedModule";
        assert_eq!(
            issue(&target, &mut scenario, finish_a, &finish).as_deref(),
            Ok("finished ModuleLoadEnded(Finished)")
        );
        assert_eq!(
            issue(&target, &mut scenario, finish_a, &finish).as_deref(),
            Ok("no-load swell.host.NotHeld")
        );
        assert_eq!(status(&mut scenario, &importer), Some(ModuleStatus::New));
        let mut fail = fields(&[("agent_id", AGENT), ("load_id", second.as_str())]);
        fail.insert("module_id".to_owned(), Node::Null);
        let failed = target
            .issue(
                &mut scenario,
                "swell.host.FinishLoadingImportedModule",
                &fail,
            )
            .map(|answer| line(&answer))
            .map_err(|error| error.to_string());
        assert_eq!(failed.as_deref(), Ok("failed ModuleLoadEnded(Failed)"));
        assert_eq!(status(&mut scenario, &importer), Some(ModuleStatus::New));

        let importer = module(&mut scenario, "import './c.mjs';");
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(Some(_))));
        let load_id = format!("00000006-0000-4000-8000-{:012x}", scenario.made);
        let other = create_agent_input(limits());
        let made = create_agent(&mut scenario, &mut Input::new("CreateAgent", &other));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let other = format!("00000001-0000-4000-8000-{:012x}", scenario.made);
        let dependency = module(&mut scenario, "export default 2;");
        let held_elsewhere = [
            ("agent_id", other.as_str()),
            ("load_id", load_id.as_str()),
            ("module_id", dependency.as_str()),
        ];
        let foreign = issue(&target, &mut scenario, finish_a, &held_elsewhere);
        assert!(
            foreign
                .as_ref()
                .is_err_and(|error| error.contains("HOST-153")),
            "{foreign:?}"
        );
        for (agent, load, outcome) in [
            (
                "00000001-0000-4000-8000-0000000000ff",
                load_id.as_str(),
                "no-agent",
            ),
            (AGENT, "00000006-0000-4000-8000-0000000000ff", "no-load"),
        ] {
            let finish = [
                ("agent_id", agent),
                ("load_id", load),
                ("module_id", dependency.as_str()),
            ];
            assert_eq!(
                issue(&target, &mut scenario, finish_a, &finish),
                Ok(format!("{outcome} swell.host.NotHeld"))
            );
        }
        let finish = [
            ("agent_id", AGENT),
            ("load_id", load_id.as_str()),
            ("module_id", dependency.as_str()),
        ];
        assert_eq!(
            issue(&target, &mut scenario, finish_a, &finish).as_deref(),
            Ok("finished ModuleLoadEnded(Finished)")
        );
        assert_eq!(
            status(&mut scenario, &importer),
            Some(ModuleStatus::Unlinked)
        );
    }

    /// The settle of a top-level `await` through the target: read after the target's own
    /// checkpoint, once; a module that never waited, and a module a checkpoint that runs no job
    /// left waiting, are not settled.
    #[test]
    fn a_settle_is_read_after_a_checkpoint_the_target_makes() {
        let target = target();
        let mut scenario = agent_and_realm();
        let waits = |scenario: &mut Scenario, source: &str| {
            let module_id = module(scenario, source);
            let module = [("agent_id", AGENT), ("module_id", module_id.as_str())];
            for command in ["LoadRequestedModules", "LinkModule"] {
                assert!(issue(&target, scenario, command, &module).is_ok());
            }
            let evaluated = issue(&target, scenario, "EvaluateModule", &module);
            (module_id, evaluated)
        };
        let (module_id, evaluated) = waits(&mut scenario, "await 0;");
        assert_eq!(
            evaluated.as_deref(),
            Ok("waiting ModuleStatusChanged(EvaluatingAsync)")
        );
        let module = [("agent_id", AGENT), ("module_id", module_id.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "EvaluateModule", &module).as_deref(),
            Ok("already-evaluated")
        );
        let settled = target
            .awaited_settle(&mut scenario, &module_id)
            .expect("the await answers")
            .expect("the module settled");
        assert_eq!(line(&settled.0), "settled ModuleStatusChanged(Evaluated)");
        assert_eq!(settled.1.get("agent_id"), Some(&values::text(AGENT)));
        assert_eq!(settled.1.get("module_id"), Some(&values::text(&module_id)));
        assert!(matches!(
            target.awaited_settle(&mut scenario, &module_id),
            Ok(None)
        ));

        let (module_id, evaluated) = waits(&mut scenario, "export default 1;");
        assert_eq!(
            evaluated.as_deref(),
            Ok("evaluated ModuleStatusChanged(Evaluated)")
        );
        assert!(matches!(
            target.awaited_settle(&mut scenario, &module_id),
            Ok(None)
        ));

        fn runs_no_job(
            _agent: &mut Agent<ConformanceHost>,
        ) -> Result<Outcome<CheckpointReport>, HostError> {
            Ok(Outcome::Normal(CheckpointReport {
                promise_jobs: 0,
                host_microtasks: 0,
            }))
        }
        let (module_id, _) = waits(&mut scenario, "await 0;");
        let planted = SwellTarget::new(ImplementationIdentity::new("swell", "test"), sets_the_flag)
            .with_checkpoint(runs_no_job);
        assert!(matches!(
            planted.awaited_settle(&mut scenario, &module_id),
            Ok(None)
        ));
        assert_eq!(
            status(&mut scenario, &module_id),
            Some(ModuleStatus::EvaluatingAsync)
        );
        assert!(matches!(
            target.awaited_settle(&mut scenario, &module_id),
            Ok(Some(_))
        ));
    }

    /// What the target answers without a call or as unsupported for the module commands: a
    /// realm of another agent in `ParseModule` (HOST-31), a module it does not hold (`no-module`)
    /// and one it holds named with another agent (HOST-153), a forced `faulted` on an alive
    /// agent; and `threw` of a link whose import
    /// does not resolve, the module left `Unlinked`.
    #[test]
    fn a_module_command_refuses_what_the_interface_has_no_call_for() {
        let target = target();
        let mut scenario = agent_and_realm();
        let other = create_agent_input(limits());
        let made = create_agent(&mut scenario, &mut Input::new("CreateAgent", &other));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let other = "00000001-0000-4000-8000-000000000003";
        let foreign = issue(
            &target,
            &mut scenario,
            "ParseModule",
            &[
                ("agent_id", other),
                ("realm_id", REALM),
                ("source_text", "1;"),
            ],
        );
        assert!(
            foreign
                .as_ref()
                .is_err_and(|error| error.contains("HOST-31")),
            "{foreign:?}"
        );
        assert_eq!(
            issue(
                &target,
                &mut scenario,
                "ParseModule",
                &[
                    ("agent_id", AGENT),
                    ("realm_id", REALM),
                    ("source_text", "export default ;")
                ],
            )
            .as_deref(),
            Ok("parse-failed swell.host.ParseFailed")
        );
        let importer = module(&mut scenario, "import { x } from './x.mjs';");
        let no_module = "no-module swell.host.NotHeld";
        for command in ["LoadRequestedModules", "LinkModule", "EvaluateModule"] {
            let unknown = "00000005-0000-4000-8000-0000000000ff";
            for agent in [AGENT, other] {
                let input = [("agent_id", agent), ("module_id", unknown)];
                assert_eq!(
                    issue(&target, &mut scenario, command, &input).as_deref(),
                    Ok(no_module)
                );
            }
            let input = [("agent_id", other), ("module_id", importer.as_str())];
            let foreign = issue(&target, &mut scenario, command, &input);
            assert!(
                foreign
                    .as_ref()
                    .is_err_and(|error| error.contains("HOST-153")),
                "{foreign:?}"
            );
            let module = ModuleCommand::of(&format!("swell.host.{command}"));
            scenario.forced = module.map(Forced::ModuleFaulted);
            let input = [("agent_id", AGENT), ("module_id", importer.as_str())];
            let forced = issue(&target, &mut scenario, command, &input);
            assert!(
                forced
                    .as_ref()
                    .is_err_and(|error| error.contains("faulted")),
                "{forced:?}"
            );
            assert_eq!(scenario.forced, None);
        }
        let input = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert!(issue(&target, &mut scenario, "LoadRequestedModules", &input).is_ok());
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(Some(_))));
        let load_id = format!("00000006-0000-4000-8000-{:012x}", scenario.made);
        let exporter = module(&mut scenario, "export const y = 1;");
        let finish = [
            ("agent_id", AGENT),
            ("load_id", load_id.as_str()),
            ("module_id", exporter.as_str()),
        ];
        assert!(
            issue(
                &target,
                &mut scenario,
                "FinishLoadingImportedModule",
                &finish
            )
            .is_ok()
        );
        assert_eq!(
            status(&mut scenario, &importer),
            Some(ModuleStatus::Unlinked)
        );
        assert_eq!(
            issue(&target, &mut scenario, "LinkModule", &input).as_deref(),
            Ok("threw swell.host.Thrown")
        );
        assert_eq!(
            status(&mut scenario, &importer),
            Some(ModuleStatus::Unlinked)
        );

        // A faulted agent: a forced `faulted` is reached, and so is the call's own answer.
        if let Some(agent) = scenario.agents.get_mut(AGENT) {
            agent.inject_fault(FaultPoint::Collect);
            assert!(agent.collect().is_ok());
        }
        let faulted = "faulted swell.host.Faulted";
        for command in ["LoadRequestedModules", "LinkModule", "EvaluateModule"] {
            assert_eq!(
                issue(&target, &mut scenario, command, &input).as_deref(),
                Ok(faulted)
            );
            let unknown = [
                ("agent_id", AGENT),
                ("module_id", "00000005-0000-4000-8000-0000000000ff"),
            ];
            scenario.forced =
                ModuleCommand::of(&format!("swell.host.{command}")).map(Forced::ModuleFaulted);
            assert_eq!(
                issue(&target, &mut scenario, command, &unknown).as_deref(),
                Ok(faulted)
            );
        }
    }

    /// An importer of `./a.mjs` on `AGENT` whose load is requested and awaited, with the
    /// identity of the importer and of the load.
    fn requested_load(scenario: &mut Scenario, target: &SwellTarget) -> (String, String) {
        let importer = module(scenario, "import './a.mjs';");
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(target, scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        assert!(matches!(awaited_load(scenario, AGENT), Ok(Some(_))));
        let load_id = format!("00000006-0000-4000-8000-{:012x}", scenario.made);
        (importer, load_id)
    }

    /// `AGENT` faulted by the interface's own fault switch.
    fn fault(scenario: &mut Scenario) {
        let agent = scenario.agents.get_mut(AGENT).expect("the agent is held");
        agent.inject_fault(FaultPoint::Collect);
        assert!(agent.collect().is_ok());
    }

    /// The line `swell.host.<command>` with `input` answers over `target`, or whether its error
    /// is `unsupported` (not an adapter failure, `unavailable`) and its text.
    fn answer_of(
        target: &SwellTarget,
        scenario: &mut Scenario,
        command: &str,
        input: &BTreeMap<String, Node>,
    ) -> Result<String, (bool, String)> {
        target
            .issue(scenario, &format!("swell.host.{command}"), input)
            .map(|answer| line(&answer))
            .map_err(|error| (error.is_unsupported(), error.to_string()))
    }

    /// The model's order of `FinishLoadingImportedModule`: `faulted` (`when_related` on the
    /// agent) before `failed`, so a finish with no module on a faulted agent is `faulted`, read
    /// before the target makes the thrown `TypeError` (which a faulted agent refuses), and the
    /// request stays held.
    #[test]
    fn a_failed_finish_on_a_faulted_agent_is_faulted() {
        let target = target();
        let mut scenario = agent_and_realm();
        let (_, load_id) = requested_load(&mut scenario, &target);
        fault(&mut scenario);
        let mut fail = fields(&[("agent_id", AGENT), ("load_id", load_id.as_str())]);
        fail.insert("module_id".to_owned(), Node::Null);
        let name = "FinishLoadingImportedModule";
        for _ in 0..2 {
            let failed = answer_of(&target, &mut scenario, name, &fail);
            assert_eq!(failed, Ok("faulted swell.host.Faulted".to_owned()));
        }
        assert!(scenario.loads.contains_key(&load_id));
    }

    /// A finish with a module on a faulted agent is `faulted`, and the request stays held under
    /// its `load_id`, so a second finish is `faulted` again and not `no-load`.
    #[test]
    fn a_finish_with_a_module_on_a_faulted_agent_keeps_its_load() {
        let target = target();
        let mut scenario = agent_and_realm();
        let (_, load_id) = requested_load(&mut scenario, &target);
        let dependency = module(&mut scenario, "export default 1;");
        fault(&mut scenario);
        let finish = fields(&[
            ("agent_id", AGENT),
            ("load_id", load_id.as_str()),
            ("module_id", dependency.as_str()),
        ]);
        for _ in 0..2 {
            assert_eq!(
                answer_of(
                    &target,
                    &mut scenario,
                    "FinishLoadingImportedModule",
                    &finish
                ),
                Ok("faulted swell.host.Faulted".to_owned())
            );
        }
    }

    /// `no-module` is the model's `unknown_instance` branch, for an identity it holds no module
    /// of. `swell.host.Module` has no agent and the three module commands state no `no-agent`,
    /// so for a module the scenario holds the model answers by its state, and the interface
    /// answers `Err(ForeignHandle)` (HOST-153): unsupported, as for a script of another agent
    /// (HOST-45), on another agent and on one the scenario does not hold.
    #[test]
    fn a_held_module_named_with_another_agent_is_unsupported() {
        let target = target();
        let mut scenario = agent_and_realm();
        let other = create_agent_input(limits());
        let made = create_agent(&mut scenario, &mut Input::new("CreateAgent", &other));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let other = "00000001-0000-4000-8000-000000000003";
        let unknown = "00000001-0000-4000-8000-0000000000ff";
        let module_id = module(&mut scenario, "export default 1;");
        for command in ["LoadRequestedModules", "LinkModule", "EvaluateModule"] {
            for agent in [other, unknown] {
                let input = fields(&[("agent_id", agent), ("module_id", module_id.as_str())]);
                let answer = answer_of(&target, &mut scenario, command, &input);
                assert!(
                    matches!(&answer, Err((true, reason)) if reason.contains("HOST-153")),
                    "{command} on the agent {agent}: {answer:?}"
                );
            }
        }
        assert_eq!(status(&mut scenario, &module_id), Some(ModuleStatus::New));
    }

    /// `no-load` is the model's `unknown_instance` branch; `swell.host.ModuleLoad` has no agent,
    /// so a held load finished on another agent is, for the model, `finished` or `failed`, and
    /// for the interface `Err(ForeignHandle)` (HOST-153): unsupported, never `no-load`, and the
    /// request stays held for its own agent's finish.
    #[test]
    fn a_held_load_finished_on_another_agent_is_unsupported() {
        let target = target();
        let mut scenario = agent_and_realm();
        let (importer, load_id) = requested_load(&mut scenario, &target);
        let other = create_agent_input(limits());
        let made = create_agent(&mut scenario, &mut Input::new("CreateAgent", &other));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let other = format!("00000001-0000-4000-8000-{:012x}", scenario.made);
        let realm = fields(&[("agent_id", other.as_str())]);
        let made = create_realm(&mut scenario, &mut Input::new("CreateRealm", &realm));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let mut fail = fields(&[("agent_id", other.as_str()), ("load_id", load_id.as_str())]);
        fail.insert("module_id".to_owned(), Node::Null);
        let name = "FinishLoadingImportedModule";
        let answer = answer_of(&target, &mut scenario, name, &fail);
        assert!(
            matches!(&answer, Err((true, reason)) if reason.contains("HOST-153")),
            "{answer:?}"
        );
        let dependency = module(&mut scenario, "export default 1;");
        let finish = fields(&[
            ("agent_id", AGENT),
            ("load_id", load_id.as_str()),
            ("module_id", dependency.as_str()),
        ]);
        assert_eq!(
            answer_of(&target, &mut scenario, name, &finish),
            Ok("finished ModuleLoadEnded(Finished)".to_owned())
        );
        assert_eq!(
            status(&mut scenario, &importer),
            Some(ModuleStatus::Unlinked)
        );
    }

    /// The host supports the attribute key `type` (`story:json-modules`): a request with
    /// `type: "json"` reaches the hook and is requested with its attribute, which the model's
    /// `HostLoadImportedModule` carries in `attributes`; its finish with a source text module is
    /// handed back with `NotJsonModule` (HOST-64), unsupported, and the request stays held. A
    /// request with another key rejects its graph without a hook call (HOST-58).
    #[test]
    fn a_json_request_is_requested_with_its_attribute() {
        let target = target();
        let mut scenario = agent_and_realm();
        let importer = module(
            &mut scenario,
            "import data from './data.json' with { type: 'json' };",
        );
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        let (_, input) = awaited_load(&mut scenario, AGENT)
            .expect("the await answers")
            .expect("the hook was called");
        let attribute: BTreeMap<String, Node> = [
            ("key".to_owned(), values::text("type")),
            ("value".to_owned(), values::text("json")),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            input.get("attributes"),
            Some(&Node::Seq(vec![Node::Map(attribute)]))
        );
        assert_eq!(input.get("referrer"), Some(&values::text(&importer)));
        let load_id = format!("00000006-0000-4000-8000-{:012x}", scenario.made);
        let source_text = module(&mut scenario, "export default 1;");
        let finish = fields(&[
            ("agent_id", AGENT),
            ("load_id", load_id.as_str()),
            ("module_id", source_text.as_str()),
        ]);
        let name = "FinishLoadingImportedModule";
        let answer = answer_of(&target, &mut scenario, name, &finish);
        assert!(
            matches!(&answer, Err((true, reason)) if reason.contains("NotJsonModule") && reason.contains("HOST-64")),
            "{answer:?}"
        );
        assert!(scenario.loads.contains_key(&load_id));
        assert_eq!(status(&mut scenario, &importer), Some(ModuleStatus::New));

        let other_key = module(&mut scenario, "import './b.mjs' with { kind: 'x' };");
        let load = [("agent_id", AGENT), ("module_id", other_key.as_str())];
        let rejected = issue(&target, &mut scenario, "LoadRequestedModules", &load);
        assert!(
            rejected
                .as_ref()
                .is_err_and(|error| error.contains("HOST-58")),
            "{rejected:?}"
        );
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
    }

    /// A request recorded before the agent faulted and awaited after it is `requested`, the
    /// model's one outcome of `HostLoadImportedModule`, with its referrer's identity: the await
    /// reads what the hook recorded and makes no call into the agent. The request is held under
    /// its `load_id` and a finish of it on the faulted agent is `faulted`, not `no-load`.
    #[test]
    fn a_load_recorded_before_a_fault_is_requested() {
        let target = target();
        let mut scenario = agent_and_realm();
        let importer = module(&mut scenario, "import './a.mjs';");
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        fault(&mut scenario);
        let awaited = awaited_load(&mut scenario, AGENT);
        let Ok(Some((answer, input))) = awaited else {
            panic!(
                "{:?}",
                awaited.map(|step| step.map(|(answer, _)| line(&answer)))
            );
        };
        assert_eq!(line(&answer), "requested ModuleLoadRequested");
        assert_eq!(input.get("referrer"), Some(&values::text(&importer)));
        assert_eq!(input.get("specifier"), Some(&values::text("./a.mjs")));
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
        let load_id = format!("00000006-0000-4000-8000-{:012x}", scenario.made);
        let mut fail = fields(&[("agent_id", AGENT), ("load_id", load_id.as_str())]);
        fail.insert("module_id".to_owned(), Node::Null);
        assert_eq!(
            answer_of(&target, &mut scenario, "FinishLoadingImportedModule", &fail),
            Ok("faulted swell.host.Faulted".to_owned())
        );
    }

    /// A module asked to load twice while its load is pending gets the hook again
    /// (HOST-56); each request is awaited under its own `load_id` in order; a finish of the
    /// second with another module is handed back (HOST-63) and stays held under the same
    /// `load_id`, so a finish with the first module then ends it.
    #[test]
    fn two_requests_of_one_module_are_awaited_and_finished_in_order() {
        let target = target();
        let mut scenario = agent_and_realm();
        let importer = module(&mut scenario, "import './a.mjs';");
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        for _ in 0..2 {
            assert_eq!(
                issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
                Ok("loading")
            );
        }
        let mut loads = Vec::new();
        for _ in 0..2 {
            let (_, input) = awaited_load(&mut scenario, AGENT)
                .expect("the await answers")
                .expect("the hook was called");
            assert_eq!(input.get("specifier"), Some(&values::text("./a.mjs")));
            loads.push(format!("00000006-0000-4000-8000-{:012x}", scenario.made));
        }
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
        let [first, second] = loads.as_slice() else {
            panic!("two loads: {loads:?}");
        };
        assert!(first < second);
        let dependency = module(&mut scenario, "export default 1;");
        let other = module(&mut scenario, "export default 2;");
        let finish = |load_id: &str, module_id: &str| {
            fields(&[
                ("agent_id", AGENT),
                ("load_id", load_id),
                ("module_id", module_id),
            ])
        };
        let ended = Ok("finished ModuleLoadEnded(Finished)".to_owned());
        let name = "FinishLoadingImportedModule";
        assert_eq!(
            answer_of(&target, &mut scenario, name, &finish(first, &dependency)),
            ended
        );
        assert_eq!(
            status(&mut scenario, &importer),
            Some(ModuleStatus::Unlinked)
        );
        let mismatch = answer_of(&target, &mut scenario, name, &finish(second, &other));
        assert!(matches!(mismatch, Err((true, _))), "{mismatch:?}");
        assert_eq!(
            answer_of(&target, &mut scenario, name, &finish(second, &dependency)),
            ended
        );
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("already-loaded")
        );
    }

    /// Each request the host of `AGENT` recorded and no await answered, oldest first: the
    /// `module_id` of its referrer, whether that referrer is a script, whether the request is
    /// of `import()`, and its specifier.
    fn recorded(scenario: &mut Scenario) -> Vec<(Option<String>, bool, bool, String)> {
        let Some(agent) = scenario.agents.get_mut(AGENT) else {
            return Vec::new();
        };
        agent
            .host_mut()
            .loads
            .iter()
            .map(|recorded| {
                (
                    recorded.referrer.clone(),
                    matches!(recorded.request.referrer(), Referrer::Script(_)),
                    recorded.request.is_dynamic(),
                    String::from_utf16_lossy(recorded.request.specifier()),
                )
            })
            .collect()
    }

    /// A request of `import()`, whose referrer is a script, the model does not state
    /// (`swell.host.ModuleLoad`, `UNMAPPED:`, HOST-65, HOST-66). Made by a script before a
    /// module load is awaited, it is recorded with no referrer identity; the await of the module
    /// load answers the module's request and not the older `import()` one, a second await
    /// answers none, and the `import()` request stays recorded with its promise pending, after
    /// a checkpoint too.
    #[test]
    fn an_import_call_request_stays_recorded_while_a_module_load_is_awaited() {
        let target = target();
        let mut scenario = agent_and_realm();
        let source = "var state = 'pending'; import('./dynamic.mjs').then(\
                      function () { state = 'fulfilled'; }, function () { state = 'rejected'; });";
        assert_eq!(run(&mut scenario, source), Ok("completed"));
        let dynamic = (None, true, true, "./dynamic.mjs".to_owned());
        assert_eq!(recorded(&mut scenario), [dynamic.clone()]);
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));

        let importer = module(&mut scenario, "import './a.mjs';");
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        let static_load = (Some(importer.clone()), false, false, "./a.mjs".to_owned());
        assert_eq!(recorded(&mut scenario), [dynamic.clone(), static_load]);
        let awaited = awaited_load(&mut scenario, AGENT);
        let Ok(Some((answer, input))) = awaited else {
            panic!(
                "{:?}",
                awaited.map(|step| step.map(|(answer, _)| line(&answer)))
            );
        };
        assert_eq!(line(&answer), "requested ModuleLoadRequested");
        assert_eq!(input.get("referrer"), Some(&values::text(&importer)));
        assert_eq!(input.get("specifier"), Some(&values::text("./a.mjs")));
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
        assert_eq!(recorded(&mut scenario), [dynamic.clone()]);

        assert_eq!(checkpoint(&target, &mut scenario), Ok("drained"));
        assert_eq!(
            run(&mut scenario, "if (state !== 'pending') { throw state; }"),
            Ok("completed")
        );
        assert_eq!(recorded(&mut scenario), [dynamic]);
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
    }

    /// Two requests of `import()` made by scripts, one before and one after a module request:
    /// the await answers the module's request only, a second await answers none, and both
    /// `import()` requests stay recorded in the order of their hook calls.
    #[test]
    fn two_import_call_requests_stay_recorded_around_an_awaited_module_request() {
        let target = target();
        let mut scenario = agent_and_realm();
        assert_eq!(run(&mut scenario, "import('./x.mjs');"), Ok("completed"));
        let importer = module(&mut scenario, "import './a.mjs';");
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        assert_eq!(run(&mut scenario, "import('./y.mjs');"), Ok("completed"));
        let x = (None, true, true, "./x.mjs".to_owned());
        let a = (Some(importer.clone()), false, false, "./a.mjs".to_owned());
        let y = (None, true, true, "./y.mjs".to_owned());
        assert_eq!(recorded(&mut scenario), [x.clone(), a, y.clone()]);
        let awaited = awaited_load(&mut scenario, AGENT);
        let Ok(Some((answer, input))) = awaited else {
            panic!(
                "{:?}",
                awaited.map(|step| step.map(|(answer, _)| line(&answer)))
            );
        };
        assert_eq!(line(&answer), "requested ModuleLoadRequested");
        assert_eq!(input.get("referrer"), Some(&values::text(&importer)));
        assert_eq!(input.get("specifier"), Some(&values::text("./a.mjs")));
        assert!(matches!(awaited_load(&mut scenario, AGENT), Ok(None)));
        assert_eq!(recorded(&mut scenario), [x, y]);
    }

    /// A request of `import()` made by the body of a module the target parsed: its referrer is
    /// that module, so the target records the `module_id` of the module whose body made the
    /// `import()` as the request's referrer, and the await of a module load answers that
    /// request as a `ModuleLoad` the model states, with that referrer, although its payload is
    /// a promise capability and not the graph of a `LoadRequestedModules`. The model states the
    /// referrer of an `import()` as a script or a realm only (`swell.host.ModuleLoad`), so this
    /// holds what the target does, not what the model says.
    #[test]
    fn an_import_call_of_a_module_body_is_answered_with_the_module_as_referrer() {
        let target = target();
        let mut scenario = agent_and_realm();
        let body = module(&mut scenario, "import('./b.mjs');");
        let input = [("agent_id", AGENT), ("module_id", body.as_str())];
        let mut command = |name: &str| issue(&target, &mut scenario, name, &input);
        assert_eq!(
            command("LoadRequestedModules").as_deref(),
            Ok("loaded ModuleStatusChanged(Unlinked)")
        );
        assert_eq!(
            command("LinkModule").as_deref(),
            Ok("linked ModuleStatusChanged(Linked)")
        );
        assert_eq!(
            command("EvaluateModule").as_deref(),
            Ok("evaluated ModuleStatusChanged(Evaluated)")
        );
        let dynamic = (Some(body.clone()), false, true, "./b.mjs".to_owned());
        assert_eq!(recorded(&mut scenario), [dynamic]);
        let awaited = awaited_load(&mut scenario, AGENT);
        let Ok(Some((answer, input))) = awaited else {
            panic!(
                "{:?}",
                awaited.map(|step| step.map(|(answer, _)| line(&answer)))
            );
        };
        assert_eq!(line(&answer), "requested ModuleLoadRequested");
        assert_eq!(input.get("referrer"), Some(&values::text(&body)));
        assert_eq!(input.get("specifier"), Some(&values::text("./b.mjs")));
        assert!(recorded(&mut scenario).is_empty());
    }

    /// The settle of modules whose job never comes, whose job throws, and whose job a budget
    /// ends; and a body that throws at once. None loops, none is an adapter failure.
    #[test]
    fn a_settle_waits_throws_or_is_cut_without_an_adapter_failure() {
        let target = target();
        let mut scenario = agent_and_realm();
        let evaluated = |scenario: &mut Scenario, source: &str| {
            let module_id = module(scenario, source);
            let input = [("agent_id", AGENT), ("module_id", module_id.as_str())];
            for command in ["LoadRequestedModules", "LinkModule"] {
                assert!(issue(&target, scenario, command, &input).is_ok());
            }
            let answer = issue(&target, scenario, "EvaluateModule", &input);
            (module_id, answer)
        };
        let waiting = Ok("waiting ModuleStatusChanged(EvaluatingAsync)".to_owned());

        let (never, answer) = evaluated(&mut scenario, "await new Promise(function () {});");
        assert_eq!(answer, waiting);
        for _ in 0..2 {
            assert!(matches!(
                target.awaited_settle(&mut scenario, &never),
                Ok(None)
            ));
        }
        assert_eq!(
            status(&mut scenario, &never),
            Some(ModuleStatus::EvaluatingAsync)
        );

        let (late, answer) = evaluated(&mut scenario, "await 0; throw new Error('late');");
        assert_eq!(answer, waiting);
        let settled = target.awaited_settle(&mut scenario, &late);
        assert!(
            matches!(&settled, Ok(Some((answer, _))) if line(answer) == "settled ModuleStatusChanged(Evaluated)"),
            "{:?}",
            settled.map(|step| step.map(|(answer, _)| line(&answer)))
        );

        let (cut, answer) = evaluated(&mut scenario, "await 0; while (true) {}");
        assert_eq!(answer, waiting);
        let settled = target.awaited_settle(&mut scenario, &cut);
        assert!(
            matches!(settled, Ok(None)),
            "{:?}",
            settled.map(|s| s.is_some())
        );
        let input = fields(&[("agent_id", AGENT), ("module_id", cut.as_str())]);
        for command in ["LinkModule", "EvaluateModule", "LoadRequestedModules"] {
            let answer = answer_of(&target, &mut scenario, command, &input);
            assert!(
                matches!(answer, Ok(_) | Err((true, _))),
                "{command} after a cut settle: {answer:?}"
            );
        }

        let (threw, answer) = evaluated(&mut scenario, "throw new Error('at once');");
        assert_eq!(
            answer.as_deref(),
            Ok("evaluated ModuleStatusChanged(Evaluated)")
        );
        let input = [("agent_id", AGENT), ("module_id", threw.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "EvaluateModule", &input).as_deref(),
            Ok("already-evaluated")
        );

        let (spins, answer) = evaluated(&mut scenario, "while (true) {}");
        assert!(
            answer
                .as_ref()
                .is_err_and(|error| error.contains("StepBudget")),
            "{answer:?}"
        );
        let input = fields(&[("agent_id", AGENT), ("module_id", spins.as_str())]);
        for command in ["LinkModule", "EvaluateModule", "LoadRequestedModules"] {
            let answer = answer_of(&target, &mut scenario, command, &input);
            assert!(
                matches!(answer, Ok(_) | Err((true, _))),
                "{command} after a cut evaluation: {answer:?}"
            );
        }
    }

    /// A finished load stays a row of the model in state `Finished`, so its
    /// `unknown_instance` branch `no-load` does not hold; on a faulted agent the model's
    /// `faulted` (`when_related` on the agent, after `no-load` and `no-agent`) answers.
    #[test]
    fn a_finished_load_finished_again_on_a_faulted_agent_is_faulted() {
        let target = target();
        let mut scenario = agent_and_realm();
        let (_, load_id) = requested_load(&mut scenario, &target);
        let dependency = module(&mut scenario, "export default 1;");
        let finish = fields(&[
            ("agent_id", AGENT),
            ("load_id", load_id.as_str()),
            ("module_id", dependency.as_str()),
        ]);
        let name = "FinishLoadingImportedModule";
        assert_eq!(
            answer_of(&target, &mut scenario, name, &finish),
            Ok("finished ModuleLoadEnded(Finished)".to_owned())
        );
        fault(&mut scenario);
        assert_eq!(
            answer_of(&target, &mut scenario, name, &finish),
            Ok("faulted swell.host.Faulted".to_owned())
        );
    }

    /// A load id nobody holds on a faulted agent is `no-load`, the model's
    /// first branch, before `faulted`.
    #[test]
    fn an_unknown_load_on_a_faulted_agent_is_no_load() {
        let target = target();
        let mut scenario = agent_and_realm();
        fault(&mut scenario);
        let finish = fields(&[
            ("agent_id", AGENT),
            ("load_id", "00000006-0000-4000-8000-0000000000ff"),
        ]);
        assert_eq!(
            answer_of(
                &target,
                &mut scenario,
                "FinishLoadingImportedModule",
                &finish
            ),
            Ok("no-load swell.host.NotHeld".to_owned())
        );
    }

    /// The commands refused for another agent leave the module as it was, and
    /// its own agent then loads, links and evaluates it.
    #[test]
    fn a_module_refused_for_another_agent_is_run_by_its_own() {
        let target = target();
        let mut scenario = agent_and_realm();
        let other = create_agent_input(limits());
        let made = create_agent(&mut scenario, &mut Input::new("CreateAgent", &other));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let other = "00000001-0000-4000-8000-000000000003";
        let module_id = module(&mut scenario, "export default 1;");
        for command in ["LoadRequestedModules", "LinkModule", "EvaluateModule"] {
            let input = fields(&[("agent_id", other), ("module_id", module_id.as_str())]);
            let answer = answer_of(&target, &mut scenario, command, &input);
            assert!(matches!(answer, Err((true, _))), "{command}: {answer:?}");
        }
        let own = [("agent_id", AGENT), ("module_id", module_id.as_str())];
        let mut run = |command: &str| issue(&target, &mut scenario, command, &own);
        assert_eq!(
            run("LoadRequestedModules").as_deref(),
            Ok("loaded ModuleStatusChanged(Unlinked)")
        );
        assert_eq!(
            run("LinkModule").as_deref(),
            Ok("linked ModuleStatusChanged(Linked)")
        );
        assert_eq!(
            run("EvaluateModule").as_deref(),
            Ok("evaluated ModuleStatusChanged(Evaluated)")
        );
    }

    /// The attribute as the model's `ImportAttribute` (`key`, `value`, both
    /// String), read through escapes; a JSON request and a plain one are awaited in source
    /// order under rising ids; a JSON request handed back with `NotJsonModule` is then failed
    /// by a finish with no module, and is gone after.
    #[test]
    fn json_requests_are_awaited_in_order_and_failed_after_a_hand_back() {
        let target = target();
        let mut scenario = agent_and_realm();
        let attribute = |key: &str, value: &str| {
            let map: BTreeMap<String, Node> = [
                ("key".to_owned(), values::text(key)),
                ("value".to_owned(), values::text(value)),
            ]
            .into_iter()
            .collect();
            Node::Map(map)
        };
        let importer = module(
            &mut scenario,
            "import d from './d.json' with { \"t\\u0079pe\": 'js\\u006fn' }; import './p.mjs';",
        );
        let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
        assert_eq!(
            issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
            Ok("loading")
        );
        let mut loads = Vec::new();
        for (specifier, attributes) in [
            ("./d.json", vec![attribute("type", "json")]),
            ("./p.mjs", Vec::new()),
        ] {
            let (answer, input) = awaited_load(&mut scenario, AGENT)
                .expect("the await answers")
                .expect("the hook was called");
            assert_eq!(input.get("specifier"), Some(&values::text(specifier)));
            assert_eq!(
                input.get("attributes"),
                Some(&Node::Seq(attributes.clone()))
            );
            let payload = answer
                .events
                .first()
                .map(|(_, payload)| payload.clone())
                .unwrap_or_default();
            assert!(
                payload.iter().any(|(field, value)| *field == "attributes"
                    && *value == Node::Seq(attributes.clone())),
                "{specifier}"
            );
            loads.push(format!("00000006-0000-4000-8000-{:012x}", scenario.made));
        }
        let [json, plain] = loads.as_slice() else {
            panic!("two loads: {loads:?}");
        };
        assert!(json < plain);
        let source_text = module(&mut scenario, "export default 1;");
        let name = "FinishLoadingImportedModule";
        let finish = fields(&[
            ("agent_id", AGENT),
            ("load_id", json.as_str()),
            ("module_id", source_text.as_str()),
        ]);
        let handed_back = answer_of(&target, &mut scenario, name, &finish);
        assert!(matches!(handed_back, Err((true, _))), "{handed_back:?}");
        let mut fail = fields(&[("agent_id", AGENT), ("load_id", json.as_str())]);
        fail.insert("module_id".to_owned(), Node::Null);
        assert_eq!(
            answer_of(&target, &mut scenario, name, &fail),
            Ok("failed ModuleLoadEnded(Failed)".to_owned())
        );
        assert_eq!(
            answer_of(&target, &mut scenario, name, &fail),
            Ok("no-load swell.host.NotHeld".to_owned())
        );
    }

    /// Two modules parsed from one source get two identities, and each
    /// request names its own referrer, in the order of the loads.
    #[test]
    fn a_source_parsed_twice_names_each_referrer() {
        let target = target();
        let mut scenario = agent_and_realm();
        let first = module(&mut scenario, "import './a.mjs';");
        let second = module(&mut scenario, "import './a.mjs';");
        assert_ne!(first, second);
        for importer in [&second, &first] {
            let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
            assert_eq!(
                issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
                Ok("loading")
            );
        }
        for importer in [&second, &first] {
            let (_, input) = awaited_load(&mut scenario, AGENT)
                .expect("the await answers")
                .expect("the hook was called");
            assert_eq!(input.get("referrer"), Some(&values::text(importer)));
        }
    }

    /// An await refused for a request the model cannot state (a specifier
    /// with a lone surrogate, HOST-35) keeps the request first in the host's record, so the
    /// next await answers the same request, and no request is lost.
    #[test]
    fn a_refused_await_keeps_its_request_first() {
        let target = target();
        let mut scenario = agent_and_realm();
        let lone = module(&mut scenario, "import '\\uD800';");
        let plain = module(&mut scenario, "import './b.mjs';");
        for importer in [&lone, &plain] {
            let load = [("agent_id", AGENT), ("module_id", importer.as_str())];
            assert_eq!(
                issue(&target, &mut scenario, "LoadRequestedModules", &load).as_deref(),
                Ok("loading")
            );
        }
        let recorded = |scenario: &mut Scenario| {
            scenario
                .agents
                .get_mut(AGENT)
                .map(|agent| agent.host_mut().loads.len())
        };
        for _ in 0..2 {
            let awaited = awaited_load(&mut scenario, AGENT);
            assert!(
                awaited.as_ref().is_err_and(|error| error.is_unsupported()),
                "{:?}",
                awaited.map(|step| step.map(|(answer, _)| line(&answer)))
            );
            assert_eq!(recorded(&mut scenario), Some(2));
        }
    }

    /// A module command on a faulted agent answers `faulted` before it looks at whose module it
    /// names, as the engine checks the agent first (HOST-48), so a module of another agent is
    /// `faulted` there and not unsupported; an id nobody holds stays `no-module`.
    #[test]
    fn a_module_of_another_agent_on_a_faulted_agent_is_faulted() {
        let target = target();
        let mut scenario = agent_and_realm();
        let other = create_agent_input(limits());
        let made = create_agent(&mut scenario, &mut Input::new("CreateAgent", &other));
        assert!(made.is_ok_and(|answer| created(&answer)));
        let other = "00000001-0000-4000-8000-000000000003";
        let module_id = module(&mut scenario, "export default 1;");
        let agent = scenario
            .agents
            .get_mut(other)
            .expect("the other agent is held");
        agent.inject_fault(FaultPoint::Collect);
        assert!(agent.collect().is_ok());
        let unknown = "00000005-0000-4000-8000-0000000000ff";
        for command in ["LoadRequestedModules", "LinkModule", "EvaluateModule"] {
            for (module, outcome) in [
                (module_id.as_str(), "faulted swell.host.Faulted"),
                (unknown, "no-module swell.host.NotHeld"),
            ] {
                let input = fields(&[("agent_id", other), ("module_id", module)]);
                assert_eq!(
                    answer_of(&target, &mut scenario, command, &input),
                    Ok(outcome.to_owned()),
                    "{command} with {module}"
                );
            }
        }
        assert_eq!(status(&mut scenario, &module_id), Some(ModuleStatus::New));
    }
}

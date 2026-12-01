//! Requirements of the host interface that are held by the compiler: each is a `compile_fail`
//! doc test on an item of its own, named after the requirement, and compiled only when the doc
//! tests are collected (`cfg(doctest)`). A `compile_fail` test passes on any compile error, and
//! stable rustdoc does not check the error code it names (measured: the test below passed with
//! `E0599` in place of `E0277`). So each one has a twin that compiles and differs from it in one
//! token only, which shows that the failure comes from that token.
//! (`docs/design/host-interface.md`, decisions 1 and 12.)
//!
//! A host of a doc test implements the five required hooks of decision 16; the hidden lines of
//! each block give the same one.

/// The static assertion of HOST-136: `InterruptHandle` is `Send` (and `Sync`, decision 12).
const _: fn() = || {
    fn send_and_sync<T: Send + Sync>() {}
    send_and_sync::<crate::InterruptHandle>();
};

/// HOST-136: an `Agent` is not `Send` (decision 1). Passing one to a function that requires
/// `Send` does not compile:
///
/// ```compile_fail,E0277
/// # use swell::{HookCx, Job, LoadRequest, ObjectRef};
/// struct NoHooks;
/// impl swell::Host for NoHooks {
/// #   fn host_enqueue_generic_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_enqueue_timeout_job(_: &mut HookCx<'_, Self>, _: Job, _: f64) {}
/// #   fn host_enqueue_finalization_registry_cleanup_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_load_imported_module(_: &mut HookCx<'_, Self>, _: LoadRequest) {}
/// #   fn host_system_utc_epoch_nanoseconds(_: &mut HookCx<'_, Self>, _: ObjectRef) -> i128 { 0 }
/// }
/// fn requires<T: Send>(_: T) {}
/// fn give(agent: swell::Agent<NoHooks>) {
///     requires(agent);
/// }
/// ```
///
/// and the same code with `Sized` in place of `Send` compiles:
///
/// ```
/// # use swell::{HookCx, Job, LoadRequest, ObjectRef};
/// struct NoHooks;
/// impl swell::Host for NoHooks {
/// #   fn host_enqueue_generic_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_enqueue_timeout_job(_: &mut HookCx<'_, Self>, _: Job, _: f64) {}
/// #   fn host_enqueue_finalization_registry_cleanup_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_load_imported_module(_: &mut HookCx<'_, Self>, _: LoadRequest) {}
/// #   fn host_system_utc_epoch_nanoseconds(_: &mut HookCx<'_, Self>, _: ObjectRef) -> i128 { 0 }
/// }
/// fn requires<T: Sized>(_: T) {}
/// fn give(agent: swell::Agent<NoHooks>) {
///     requires(agent);
/// }
/// ```
#[cfg(doctest)]
pub fn host_136_agent_is_not_send() {}

/// HOST-4: `HookCx` has no method that calls a function, constructs or evaluates a script
/// (decision 1). A call through a `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx, Value};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>) {
///     let _ = cx.call(Value::Undefined, Value::Undefined, &[]);
/// }
/// ```
///
/// and the same call through a `Cx` compiles:
///
/// ```
/// use swell::{Host, Cx, Value};
/// fn hook<H: Host>(cx: &mut Cx<'_, H>) {
///     let _ = cx.call(Value::Undefined, Value::Undefined, &[]);
/// }
/// ```
///
/// A construct through a `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx, Value};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>) {
///     let _ = cx.construct(Value::Undefined, &[], None);
/// }
/// ```
///
/// and the same construct through a `Cx` compiles:
///
/// ```
/// use swell::{Host, Cx, Value};
/// fn hook<H: Host>(cx: &mut Cx<'_, H>) {
///     let _ = cx.construct(Value::Undefined, &[], None);
/// }
/// ```
///
/// An evaluation of a script through a `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx, ScriptRef};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>, script: ScriptRef) {
///     let _ = cx.evaluate_script(script);
/// }
/// ```
///
/// Its twin, the same evaluation through a `Cx`, comes with `Cx::evaluate_script`
/// (`story:interpreter-and-script-entry-points`); until then `Cx` has no such method either, so
/// this third block shows only that `HookCx` has none.
#[cfg(doctest)]
pub fn host_4_hook_cx_cannot_call_construct_or_evaluate_a_script() {}

/// HOST-5: a call on `&mut Agent` made from inside a host function or hook of the same agent
/// does not compile (decision 1). Inside a `with_cx` closure, the agent is borrowed by the call
/// that runs the closure:
///
/// ```compile_fail,E0499
/// # use swell::{Agent, HookCx, Job, Limits, LoadRequest, ObjectRef, Outcome, Seeds, Value};
/// # struct NoHooks;
/// # impl swell::Host for NoHooks {
/// #   fn host_enqueue_generic_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_enqueue_timeout_job(_: &mut HookCx<'_, Self>, _: Job, _: f64) {}
/// #   fn host_enqueue_finalization_registry_cleanup_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_load_imported_module(_: &mut HookCx<'_, Self>, _: LoadRequest) {}
/// #   fn host_system_utc_epoch_nanoseconds(_: &mut HookCx<'_, Self>, _: ObjectRef) -> i128 { 0 }
/// # }
/// # let limits = Limits { steps_per_entry: 1, memory_bytes: 1 << 20, frame_depth: 1,
/// #     reentry_depth: 1, parser_nesting: 1, string_length: 1 << 10, bigint_bits: 1 };
/// # let seeds = Seeds { hash_key: [0; 16], random_seed: [0; 32] };
/// let mut agent = Agent::new(NoHooks, limits, seeds).unwrap();
/// let Ok(Outcome::Normal(realm)) = agent.create_realm(None, None) else { panic!() };
/// let root = agent.with_cx(&realm, |cx| cx.root(Value::Null).unwrap()).unwrap();
/// let _ = agent.with_cx(&realm, |cx| {
///     let _ = agent.duplicate(&root);
/// });
/// ```
///
/// and the same call through the context compiles:
///
/// ```
/// # use swell::{Agent, HookCx, Job, Limits, LoadRequest, ObjectRef, Outcome, Seeds, Value};
/// # struct NoHooks;
/// # impl swell::Host for NoHooks {
/// #   fn host_enqueue_generic_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_enqueue_timeout_job(_: &mut HookCx<'_, Self>, _: Job, _: f64) {}
/// #   fn host_enqueue_finalization_registry_cleanup_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_load_imported_module(_: &mut HookCx<'_, Self>, _: LoadRequest) {}
/// #   fn host_system_utc_epoch_nanoseconds(_: &mut HookCx<'_, Self>, _: ObjectRef) -> i128 { 0 }
/// # }
/// # let limits = Limits { steps_per_entry: 1, memory_bytes: 1 << 20, frame_depth: 1,
/// #     reentry_depth: 1, parser_nesting: 1, string_length: 1 << 10, bigint_bits: 1 };
/// # let seeds = Seeds { hash_key: [0; 16], random_seed: [0; 32] };
/// let mut agent = Agent::new(NoHooks, limits, seeds).unwrap();
/// let Ok(Outcome::Normal(realm)) = agent.create_realm(None, None) else { panic!() };
/// let root = agent.with_cx(&realm, |cx| cx.root(Value::Null).unwrap()).unwrap();
/// let _ = agent.with_cx(&realm, |cx| {
///     let _ = cx.duplicate(&root);
/// });
/// ```
///
/// A host function is a `fn` item (`HostFn`), which cannot name the agent it runs in:
///
/// ```compile_fail,E0434
/// # use swell::{Agent, Completion, Cx, HookCx, HostCall, Job, Limits, LoadRequest, ObjectRef, Seeds, Value};
/// # struct NoHooks;
/// # impl swell::Host for NoHooks {
/// #   fn host_enqueue_generic_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_enqueue_timeout_job(_: &mut HookCx<'_, Self>, _: Job, _: f64) {}
/// #   fn host_enqueue_finalization_registry_cleanup_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_load_imported_module(_: &mut HookCx<'_, Self>, _: LoadRequest) {}
/// #   fn host_system_utc_epoch_nanoseconds(_: &mut HookCx<'_, Self>, _: ObjectRef) -> i128 { 0 }
/// # }
/// # let limits = Limits { steps_per_entry: 1, memory_bytes: 1 << 20, frame_depth: 1,
/// #     reentry_depth: 1, parser_nesting: 1, string_length: 1, bigint_bits: 1 };
/// # let seeds = Seeds { hash_key: [0; 16], random_seed: [0; 32] };
/// let mut agent = Agent::new(NoHooks, limits, seeds).unwrap();
/// fn steps(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
///     let _ = agent.host();
///     Ok(Value::Undefined)
/// }
/// ```
///
/// and the same function reaching the host through its context compiles:
///
/// ```
/// # use swell::{Agent, Completion, Cx, HookCx, HostCall, Job, Limits, LoadRequest, ObjectRef, Seeds, Value};
/// # struct NoHooks;
/// # impl swell::Host for NoHooks {
/// #   fn host_enqueue_generic_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_enqueue_timeout_job(_: &mut HookCx<'_, Self>, _: Job, _: f64) {}
/// #   fn host_enqueue_finalization_registry_cleanup_job(_: &mut HookCx<'_, Self>, _: Job) {}
/// #   fn host_load_imported_module(_: &mut HookCx<'_, Self>, _: LoadRequest) {}
/// #   fn host_system_utc_epoch_nanoseconds(_: &mut HookCx<'_, Self>, _: ObjectRef) -> i128 { 0 }
/// # }
/// # let limits = Limits { steps_per_entry: 1, memory_bytes: 1 << 20, frame_depth: 1,
/// #     reentry_depth: 1, parser_nesting: 1, string_length: 1, bigint_bits: 1 };
/// # let seeds = Seeds { hash_key: [0; 16], random_seed: [0; 32] };
/// let mut agent = Agent::new(NoHooks, limits, seeds).unwrap();
/// fn steps(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
///     let _ = cx.host();
///     Ok(Value::Undefined)
/// }
/// ```
#[cfg(doctest)]
pub fn host_5_agent_call_inside_a_host_function() {}

/// HOST-149: `HookCx` has no method that performs a microtask checkpoint (decision 1; decision
/// 11: a hook runs no code, and a checkpoint runs the jobs queued). A checkpoint through a
/// `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>) {
///     let _ = cx.perform_microtask_checkpoint();
/// }
/// ```
///
/// and the same checkpoint through a `Cx` compiles:
///
/// ```
/// use swell::{Host, Cx};
/// fn hook<H: Host>(cx: &mut Cx<'_, H>) {
///     let _ = cx.perform_microtask_checkpoint();
/// }
/// ```
#[cfg(doctest)]
pub fn host_149_hook_cx_cannot_perform_a_microtask_checkpoint() {}

/// HOST-150: `HookCx` has no method that evaluates a module (decision 1: a hook runs no code,
/// and a module's body is code). An evaluation through a `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx, ModuleRef};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>, module: ModuleRef) {
///     let _ = cx.evaluate_module(module);
/// }
/// ```
///
/// and the same evaluation through a `Cx` compiles:
///
/// ```
/// use swell::{Host, Cx, ModuleRef};
/// fn hook<H: Host>(cx: &mut Cx<'_, H>, module: ModuleRef) {
///     let _ = cx.evaluate_module(module);
/// }
/// ```
#[cfg(doctest)]
pub fn host_150_hook_cx_cannot_evaluate_a_module() {}

/// HOST-88: `Cx` has no `run_job` (decision 9: a job runs only when no code runs, so the method
/// takes `&mut Agent`, which no code inside an entry holds). Running a job through a `Cx` does
/// not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, Cx, Job};
/// fn host_function<H: Host>(cx: &mut Cx<'_, H>, job: Job) {
///     let _ = cx.run_job(job);
/// }
/// ```
///
/// and the same function, with the same imports and parameters, calling a method a `Cx` has
/// compiles, so the block above fails for the missing method and for nothing else:
///
/// ```
/// use swell::{Host, Cx, Job};
/// fn host_function<H: Host>(cx: &mut Cx<'_, H>, job: Job) {
///     let _ = cx.perform_microtask_checkpoint();
///     drop(job);
/// }
/// ```
#[cfg(doctest)]
pub fn host_88_cx_has_no_run_job() {}

/// HOST-151: `HookCx` has no method that runs a job (a hook runs no code, and a job is code).
/// Running a job through a `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx, Job};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>, job: Job) {
///     let _ = cx.run_job(job);
/// }
/// ```
///
/// and the same function, with the same imports and parameters, calling a method a `HookCx` has
/// compiles, so the block above fails for the missing method and for nothing else:
///
/// ```
/// use swell::{Host, HookCx, Job};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>, job: Job) {
///     let _ = cx.host_mut();
///     drop(job);
/// }
/// ```
#[cfg(doctest)]
pub fn host_151_hook_cx_has_no_run_job() {}

/// HOST-200, the half the compiler holds: `Cx` and `HookCx` have no `clear_microtasks`
/// (decision 11, "Steps, the interrupt and what a checkpoint leaves": it takes `&mut Agent`,
/// which no code inside an entry holds, so a job cannot drop the entries behind it). The other
/// half is the test `promises::host_200_clear_microtasks_empties_the_queue_without_running_anything`.
/// Emptying the queue through a `Cx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, Cx};
/// fn host_function<H: Host>(cx: &mut Cx<'_, H>) {
///     let _ = cx.clear_microtasks();
/// }
/// ```
///
/// and the same call on the `Agent` compiles:
///
/// ```
/// use swell::{Host, Agent};
/// fn host_function<H: Host>(cx: &mut Agent<H>) {
///     let _ = cx.clear_microtasks();
/// }
/// ```
///
/// Emptying the queue through a `HookCx` does not compile:
///
/// ```compile_fail,E0599
/// use swell::{Host, HookCx};
/// fn hook<H: Host>(cx: &mut HookCx<'_, H>) {
///     let _ = cx.clear_microtasks();
/// }
/// ```
///
/// and the same call on the `Agent` compiles:
///
/// ```
/// use swell::{Host, Agent};
/// fn hook<H: Host>(cx: &mut Agent<H>) {
///     let _ = cx.clear_microtasks();
/// }
/// ```
#[cfg(doctest)]
pub fn host_200_cx_and_hook_cx_have_no_clear_microtasks() {}

/// HOST-170: `get` of `Cx` and `HookCx` takes `&mut self`, since the value it reads is handed
/// out to the running scope (section 4). A read through a shared `&HookCx` does not compile:
///
/// ```compile_fail,E0596
/// use swell::{Host, HookCx, Root};
/// fn read<H: Host>(cx: &HookCx<'_, H>, root: &Root) {
///     let _ = cx.get(root);
/// }
/// ```
///
/// and the same read through a `&mut HookCx` compiles:
///
/// ```
/// use swell::{Host, HookCx, Root};
/// fn read<H: Host>(cx: &mut HookCx<'_, H>, root: &Root) {
///     let _ = cx.get(root);
/// }
/// ```
#[cfg(doctest)]
pub fn hook_cx_get_takes_mut_self() {}

/// HOST-62: a `LoadRequest` is finished at most once (section 9): the finish takes the request
/// by value, so a second finish of the same request does not compile:
///
/// ```compile_fail,E0382
/// use swell::{Host, Agent, LoadRequest, Module};
/// fn finish<H: Host>(
///     agent: &mut Agent<H>,
///     request: LoadRequest,
///     other: LoadRequest,
///     module: &Module,
/// ) {
///     let _ = agent.finish_loading_imported_module(request, Ok(module));
///     let _ = agent.finish_loading_imported_module(request, Ok(module));
/// }
/// ```
///
/// and the same two finishes of two requests compile:
///
/// ```
/// use swell::{Host, Agent, LoadRequest, Module};
/// fn finish<H: Host>(
///     agent: &mut Agent<H>,
///     request: LoadRequest,
///     other: LoadRequest,
///     module: &Module,
/// ) {
///     let _ = agent.finish_loading_imported_module(request, Ok(module));
///     let _ = agent.finish_loading_imported_module(other, Ok(module));
/// }
/// ```
#[cfg(doctest)]
pub fn host_62_a_load_request_cannot_be_finished_twice() {}
